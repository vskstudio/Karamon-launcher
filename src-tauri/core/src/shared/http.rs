use std::cell::Cell;
use std::error::Error as StdError;
use std::fmt;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::mem;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use reqwest::header::{self, HeaderMap, HeaderName, HeaderValue};
use reqwest::redirect::Policy;
use reqwest::{Client, Method, Response, StatusCode};
use serde::Serialize;
use serde::de::DeserializeOwned;
use thiserror::Error;
use tokio::runtime::{Builder, Runtime};
use tokio::time::{error::Elapsed, timeout};
use url::Url;

use super::digest::{self, Algorithm, Checksum};
use super::files::{self, AtPath, FileError};
use super::identity::LAUNCHER_NAME;
use super::locked::locked;

const MAX_REDIRECTS: usize = 10;
const RANGED_DOWNLOAD_MIN_BYTES: u64 = 8 * 1024 * 1024;
const RANGED_DOWNLOAD_PARTS: u64 = 8;
const GET_IDLE: Duration = Duration::from_secs(30);
const HEAD_IDLE: Duration = Duration::from_secs(10);
const POST_IDLE: Duration = Duration::from_secs(20);
const DOWNLOAD_RESPONSE: Duration = Duration::from_secs(60);
const NETWORK_ATTEMPTS: u32 = 4;
const FIRST_RETRY_DELAY: Duration = Duration::from_secs(1);
const MAX_RETRY_DELAY: Duration = Duration::from_secs(30);
const IDLE_CONNECTIONS: usize = 16;

/// Which delay ran out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeadlineKind {
    /// No byte came for too long.
    Idle,
    /// The server did not start to answer.
    Response,
    /// The whole request took too long.
    Total,
}

impl fmt::Display for DeadlineKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Idle => "Plus aucune donnée reçue",
            Self::Response => "Le serveur ne répond pas",
            Self::Total => "Délai total dépassé",
        })
    }
}

/// Why a request or a download failed.
#[derive(Debug, Error)]
pub enum HttpError {
    /// This address is not HTTPS.
    #[error("URL non sécurisée refusée (HTTPS requis): {0}")]
    Insecure(String),
    /// This address redirects without end.
    #[error("Trop de redirections: {0}")]
    TooManyRedirects(String),
    /// The server answered with a failure.
    #[error("HTTP {status} pour {url}")]
    Status {
        /// The HTTP status.
        status: u16,
        /// The address asked for.
        url: String,
        /// How long the server asks to wait before trying again.
        retry_after: Option<Duration>,
    },
    /// The server was too slow.
    #[error("{kind} ({} s): {url}", after.as_secs())]
    Timeout {
        /// Which delay ran out.
        kind: DeadlineKind,
        /// The length of that delay.
        after: Duration,
        /// The address asked for.
        url: String,
    },
    /// The connection closed before the end of the file.
    #[error("Téléchargement incomplet {label}: {received}/{expected} octets")]
    Incomplete {
        /// The name of the download.
        label: String,
        /// The bytes received.
        received: u64,
        /// The bytes announced.
        expected: u64,
    },
    /// The file received does not match its digest.
    #[error("{} mismatch for {label}: expected {expected}, got {actual}", algorithm.label())]
    Digest {
        /// The digest compared.
        algorithm: Algorithm,
        /// The name of the download.
        label: String,
        /// The digest announced, in hexadecimal.
        expected: String,
        /// The digest of the bytes received, in hexadecimal.
        actual: String,
    },
    /// The server cannot serve a part of the file.
    #[error(transparent)]
    RangeUnsupported(#[from] RangeRefusal),
    /// The download of this name changed on the server between two parts.
    #[error("{0} a changé sur le serveur pendant le téléchargement. Relance la synchronisation.")]
    Changed(String),
    /// The server could not be reached, or the connection broke.
    #[error("Connexion impossible: {url} ({})", root_cause(source))]
    Network {
        /// The address asked for.
        url: String,
        /// What the network client answered.
        source: reqwest::Error,
    },
    /// The answer is not the expected JSON.
    #[error("Réponse illisible: {url} ({source})")]
    Json {
        /// The address asked for.
        url: String,
        /// Where the JSON stops being valid.
        source: serde_json::Error,
    },
    /// The network client could not be built.
    #[error("Client réseau indisponible: {}", root_cause(.0))]
    Client(#[source] reqwest::Error),
    /// The thread pool of the network client could not start.
    #[error("Client réseau indisponible: {0}")]
    Runtime(#[source] io::Error),
    /// The download could not be written to the disk.
    #[error(transparent)]
    File(#[from] FileError),
}

/// Why a server cannot serve a part of a file.
#[derive(Debug, Error)]
pub enum RangeRefusal {
    /// The server did not answer with a part.
    #[error("HTTP {status} pour la plage {span} de {url}")]
    Status {
        /// The HTTP status.
        status: u16,
        /// The part asked for.
        span: Span,
        /// The address asked for.
        url: String,
    },
    /// This address answered with a part it does not describe.
    #[error("Content-Range illisible pour {0}")]
    Unreadable(String),
    /// The server answered with another part.
    #[error("Plage {start}-{end} reçue au lieu de {span} pour {url}")]
    OtherSpan {
        /// The first byte received.
        start: u64,
        /// The last byte received.
        end: u64,
        /// The part asked for.
        span: Span,
        /// The address asked for.
        url: String,
    },
    /// This address gives no strong `ETag`, so two parts may not match.
    #[error("Pas d'ETag forte pour {0}: lecture partielle impossible")]
    WeakEtag(String),
}

fn root_cause(error: &reqwest::Error) -> String {
    let mut cause: &dyn StdError = error;
    while let Some(next) = cause.source() {
        cause = next;
    }
    cause.to_string()
}

impl HttpError {
    fn refused(status: StatusCode, url: &str, headers: &HeaderMap) -> Self {
        Self::Status {
            status: status.as_u16(),
            url: url.to_owned(),
            retry_after: header_text(headers, &header::RETRY_AFTER)
                .parse()
                .ok()
                .map(Duration::from_secs),
        }
    }

    pub(crate) fn is_not_found(&self) -> bool {
        matches!(self, Self::Status { status, .. } if *status == StatusCode::NOT_FOUND)
    }

    pub(crate) fn refuses_ranges(&self) -> bool {
        matches!(self, Self::RangeUnsupported(_) | Self::Status { .. })
    }

    fn is_temporary_refusal(&self) -> bool {
        matches!(self, Self::Status { status, .. } if is_temporary(*status))
    }
}

fn is_temporary(status: u16) -> bool {
    matches!(status, 408 | 429 | 500..)
}

pub(crate) trait Transient {
    fn is_worth_retrying(&self) -> bool;
    fn retry_after(&self) -> Option<Duration>;
}

impl Transient for HttpError {
    fn is_worth_retrying(&self) -> bool {
        match self {
            Self::RangeUnsupported(_)
            | Self::Changed(_)
            | Self::Insecure(_)
            | Self::TooManyRedirects(_)
            | Self::Digest { .. } => false,
            Self::Status { status, .. } => is_temporary(*status),
            Self::File(cause) => !cause.is_lasting(),
            Self::Timeout { .. }
            | Self::Incomplete { .. }
            | Self::Network { .. }
            | Self::Json { .. }
            | Self::Client(_)
            | Self::Runtime(_) => true,
        }
    }

    fn retry_after(&self) -> Option<Duration> {
        if let Self::Status { retry_after, .. } = self {
            *retry_after
        } else {
            None
        }
    }
}

fn retry_delay(first: Duration, failed_attempts: u32, asked: Option<Duration>) -> Duration {
    let doubled = 2_u32.saturating_pow(failed_attempts.saturating_sub(1));
    first
        .saturating_mul(doubled)
        .max(asked.unwrap_or_default())
        .min(MAX_RETRY_DELAY)
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Deadlines {
    pub(crate) idle: Option<Duration>,
    pub(crate) response: Option<Duration>,
    pub(crate) total: Option<Duration>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct RequestOptions {
    pub(crate) headers: Vec<(HeaderName, String)>,
    pub(crate) deadlines: Deadlines,
}

impl RequestOptions {
    #[must_use]
    pub(crate) fn header(mut self, name: HeaderName, value: impl Into<String>) -> Self {
        self.headers.push((name, value.into()));
        self
    }

    #[must_use]
    pub(crate) fn total(mut self, total: Duration) -> Self {
        self.deadlines.total = Some(total);
        self
    }
}

#[derive(Debug, Clone)]
pub(crate) struct HttpResponse {
    pub(crate) status: u16,
    pub(crate) body: Vec<u8>,
}

impl HttpResponse {
    pub(crate) fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    pub(crate) fn json<T: DeserializeOwned>(&self) -> Option<T> {
        serde_json::from_slice(&self.body).ok()
    }
}

/// A part of a file, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Span {
    /// This many bytes at the end of the file.
    Suffix(u64),
    /// The bytes between two positions, both included.
    Slice {
        /// The first byte.
        start: u64,
        /// The last byte.
        end: u64,
    },
}

impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Suffix(length) => write!(f, "bytes=-{length}"),
            Self::Slice { start, end } => write!(f, "bytes={start}-{end}"),
        }
    }
}

#[derive(Debug)]
pub(crate) struct RangeResponse<'client> {
    pub(crate) body: BodyReader<'client>,
    pub(crate) start: u64,
    pub(crate) end: u64,
    pub(crate) total: u64,
    pub(crate) etag: String,
}

impl RangeResponse<'_> {
    pub(crate) fn length(&self) -> u64 {
        self.end.saturating_sub(self.start).saturating_add(1)
    }
}

#[derive(Debug)]
pub(crate) struct RangeBytes {
    pub(crate) body: Vec<u8>,
    pub(crate) total: u64,
    pub(crate) etag: String,
}

pub(crate) type Progress<'run> = &'run (dyn Fn(f64) + Sync);

#[derive(Clone, Copy, Default)]
pub(crate) struct Download<'run> {
    pub(crate) checksum: Option<Checksum<'run>>,
    pub(crate) label: &'run str,
    pub(crate) expected_size: Option<u64>,
    pub(crate) if_interrupted: IfInterrupted,
    pub(crate) response_timeout: Option<Duration>,
    pub(crate) on_progress: Option<Progress<'run>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum IfInterrupted {
    #[default]
    StartOver,
    Resume,
}

impl fmt::Debug for Download<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Download")
            .field("checksum", &self.checksum)
            .field("label", &self.label)
            .finish_non_exhaustive()
    }
}

pub(crate) fn is_strong_etag(etag: &str) -> bool {
    !etag.is_empty() && !etag.starts_with("W/")
}

pub(crate) fn fraction(done: u64, total: u64) -> f64 {
    const STEPS: u32 = 100_000;
    done.min(total)
        .saturating_mul(u64::from(STEPS))
        .checked_div(total)
        .and_then(|steps| u32::try_from(steps).ok())
        .map_or(0.0, |steps| f64::from(steps) / f64::from(STEPS))
}

#[derive(Debug)]
struct Watchdog {
    url: String,
    idle: Duration,
    response: Duration,
    total: Option<(Duration, Instant)>,
}

impl Watchdog {
    fn new(url: &str, deadlines: Deadlines, fallback_idle: Duration) -> Self {
        let idle = deadlines.idle.unwrap_or(fallback_idle);
        Self {
            url: url.to_owned(),
            idle,
            response: deadlines.response.unwrap_or(idle),
            total: deadlines.total.map(|total| (total, Instant::now())),
        }
    }

    fn wait(&self, kind: DeadlineKind) -> Duration {
        let own = if kind == DeadlineKind::Response {
            self.response
        } else {
            self.idle
        };
        self.total.map_or(own, |(total, since)| {
            own.min(total.saturating_sub(since.elapsed()))
        })
    }

    fn expired(&self, kind: DeadlineKind, _: Elapsed) -> HttpError {
        let (kind, after) = match self.total {
            Some((total, since)) if since.elapsed() >= total => (DeadlineKind::Total, total),
            _ if kind == DeadlineKind::Response => (kind, self.response),
            _ => (kind, self.idle),
        };
        HttpError::Timeout {
            kind,
            after,
            url: self.url.clone(),
        }
    }
}

#[derive(Debug)]
pub(crate) struct BodyReader<'client> {
    runtime: &'client Runtime,
    response: Response,
    watchdog: Watchdog,
    pending: Vec<u8>,
    position: usize,
}

impl BodyReader<'_> {
    fn accepted(self, label: &str) -> Result<Self, HttpError> {
        let status = self.response.status();
        if status.is_success() {
            Ok(self)
        } else {
            Err(HttpError::refused(status, label, self.response.headers()))
        }
    }

    pub(crate) fn next_chunk(&mut self) -> Result<Option<Vec<u8>>, HttpError> {
        let wait = self.watchdog.wait(DeadlineKind::Idle);
        self.runtime
            .block_on(async { timeout(wait, self.response.chunk()).await })
            .map_err(|elapsed| self.watchdog.expired(DeadlineKind::Idle, elapsed))?
            .map(|chunk| chunk.map(Vec::from))
            .map_err(|source| HttpError::Network {
                url: self.watchdog.url.clone(),
                source,
            })
    }

    pub(crate) fn read_all(mut self) -> Result<Vec<u8>, HttpError> {
        let mut body = Vec::new();
        while let Some(chunk) = self.next_chunk()? {
            body.extend_from_slice(&chunk);
        }
        Ok(body)
    }
}

impl Read for BodyReader<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        while self.position >= self.pending.len() {
            match self.next_chunk().map_err(io::Error::other)? {
                Some(chunk) => {
                    self.pending = chunk;
                    self.position = 0;
                }
                None => return Ok(0),
            }
        }
        let mut available = self.pending.get(self.position..).unwrap_or_default();
        let count = available.read(buf)?;
        self.position = self.position.saturating_add(count);
        Ok(count)
    }
}

/// A blocking HTTPS client that retries, resumes and checks its downloads.
#[derive(Debug)]
pub struct HttpClient {
    client: Client,
    runtime: Runtime,
    https_only: bool,
    first_retry_delay: Duration,
}

struct Request<'call> {
    method: Method,
    headers: &'call [(HeaderName, String)],
    body: Option<Vec<u8>>,
    deadlines: Deadlines,
}

impl HttpClient {
    /// Builds a client that introduces itself as this launcher version.
    ///
    /// # Errors
    ///
    /// Returns [`HttpError::Client`] or [`HttpError::Runtime`] when the system
    /// refuses the client or its threads.
    pub fn new(app_version: &str) -> Result<Self, HttpError> {
        Self::build(app_version, true, FIRST_RETRY_DELAY)
    }

    #[cfg(test)]
    pub(crate) fn for_local_tests() -> Self {
        Self::build("test", false, Duration::from_millis(1)).unwrap()
    }

    fn build(
        app_version: &str,
        https_only: bool,
        first_retry_delay: Duration,
    ) -> Result<Self, HttpError> {
        let mut headers = HeaderMap::new();
        headers.insert(header::ACCEPT, HeaderValue::from_static("*/*"));
        let client = Client::builder()
            .user_agent(format!("{LAUNCHER_NAME}/{app_version}"))
            .default_headers(headers)
            .redirect(Policy::none())
            .local_address(Some(Ipv4Addr::UNSPECIFIED.into()))
            .http1_only()
            .pool_max_idle_per_host(IDLE_CONNECTIONS)
            .build()
            .map_err(HttpError::Client)?;
        let runtime = Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .map_err(HttpError::Runtime)?;
        Ok(Self {
            client,
            runtime,
            https_only,
            first_retry_delay,
        })
    }

    pub(crate) fn retry<T, E: Transient>(
        &self,
        run: impl FnMut() -> Result<T, E>,
        on_failed_attempt: impl FnMut(),
    ) -> Result<T, E> {
        self.retry_when(E::is_worth_retrying, run, on_failed_attempt)
    }

    pub(crate) fn retry_refusals<T>(
        &self,
        run: impl FnMut() -> Result<T, HttpError>,
    ) -> Result<T, HttpError> {
        self.retry_when(HttpError::is_temporary_refusal, run, || {})
    }

    fn retry_when<T, E: Transient>(
        &self,
        accepts: impl Fn(&E) -> bool,
        mut run: impl FnMut() -> Result<T, E>,
        mut on_failed_attempt: impl FnMut(),
    ) -> Result<T, E> {
        let mut failed: u32 = 0;
        loop {
            let cause = match run() {
                Ok(value) => return Ok(value),
                Err(cause) => cause,
            };
            on_failed_attempt();
            failed = failed.saturating_add(1);
            if failed >= NETWORK_ATTEMPTS || !accepts(&cause) {
                return Err(cause);
            }
            thread::sleep(retry_delay(
                self.first_retry_delay,
                failed,
                cause.retry_after(),
            ));
        }
    }

    pub(crate) fn get(
        &self,
        url: &str,
        options: &RequestOptions,
    ) -> Result<HttpResponse, HttpError> {
        self.request(Method::GET, url, options, None)
    }

    pub(crate) fn get_text(
        &self,
        url: &str,
        options: &RequestOptions,
    ) -> Result<String, HttpError> {
        let opened = self.open(
            url,
            Request {
                method: Method::GET,
                headers: &options.headers,
                body: None,
                deadlines: options.deadlines,
            },
        )?;
        let body = opened.accepted(url)?.read_all()?;
        Ok(String::from_utf8_lossy(&body).into_owned())
    }

    pub(crate) fn get_json<T: DeserializeOwned>(&self, url: &str) -> Result<T, HttpError> {
        self.get_json_with(url, &RequestOptions::default())
    }

    pub(crate) fn get_json_with<T: DeserializeOwned>(
        &self,
        url: &str,
        options: &RequestOptions,
    ) -> Result<T, HttpError> {
        let text = self.get_text(url, options)?;
        serde_json::from_str(&text).map_err(|source| HttpError::Json {
            url: url.to_owned(),
            source,
        })
    }

    pub(crate) fn post(
        &self,
        url: &str,
        body: Vec<u8>,
        options: &RequestOptions,
    ) -> Result<HttpResponse, HttpError> {
        self.request(Method::POST, url, options, Some(body))
    }

    pub(crate) fn post_json(
        &self,
        url: &str,
        payload: &impl Serialize,
        options: &RequestOptions,
    ) -> Result<HttpResponse, HttpError> {
        let body = serde_json::to_vec(payload).map_err(|source| HttpError::Json {
            url: url.to_owned(),
            source,
        })?;
        let mut options = options.clone();
        for name in [header::ACCEPT, header::CONTENT_TYPE] {
            if !options.headers.iter().any(|(given, _)| *given == name) {
                options.headers.push((name, "application/json".to_owned()));
            }
        }
        self.post(url, body, &options)
    }

    pub(crate) fn head(&self, url: &str, options: &RequestOptions) -> Result<HeaderMap, HttpError> {
        let opened = self.open(
            url,
            Request {
                method: Method::HEAD,
                headers: &options.headers,
                body: None,
                deadlines: options.deadlines,
            },
        )?;
        Ok(opened.accepted(url)?.response.headers().clone())
    }

    pub(crate) fn open_range(
        &self,
        url: &str,
        span: Span,
        if_range: Option<&str>,
        deadlines: Deadlines,
    ) -> Result<RangeResponse<'_>, HttpError> {
        let mut headers = vec![
            (header::RANGE, span.to_string()),
            (header::ACCEPT_ENCODING, "identity".to_owned()),
        ];
        headers.extend(if_range.map(|etag| (header::IF_RANGE, etag.to_owned())));
        let body = self.open(
            url,
            Request {
                method: Method::GET,
                headers: &headers,
                body: None,
                deadlines,
            },
        )?;
        let status = body.response.status();
        let etag = header_text(body.response.headers(), &header::ETAG);
        let republished = if_range.is_some_and(|expected| etag != expected);
        if status != StatusCode::PARTIAL_CONTENT {
            if republished && status == StatusCode::OK {
                return Err(HttpError::Changed(url.to_owned()));
            }
            if is_temporary(status.as_u16()) {
                return Err(HttpError::refused(status, url, body.response.headers()));
            }
            return Err(RangeRefusal::Status {
                status: status.as_u16(),
                span,
                url: url.to_owned(),
            }
            .into());
        }
        if republished && !etag.is_empty() {
            return Err(HttpError::Changed(url.to_owned()));
        }
        let (start, end, total) = content_range(&header_text(
            body.response.headers(),
            &header::CONTENT_RANGE,
        ))
        .ok_or_else(|| RangeRefusal::Unreadable(url.to_owned()))?;
        if let Span::Slice {
            start: from,
            end: to,
        } = span
            && (start, end) != (from, to)
        {
            return Err(RangeRefusal::OtherSpan {
                start,
                end,
                span,
                url: url.to_owned(),
            }
            .into());
        }
        Ok(RangeResponse {
            body,
            start,
            end,
            total,
            etag,
        })
    }

    pub(crate) fn get_range(
        &self,
        url: &str,
        span: Span,
        if_range: Option<&str>,
    ) -> Result<RangeBytes, HttpError> {
        self.retry(|| self.range_bytes(url, span, if_range), || {})
    }

    fn range_bytes(
        &self,
        url: &str,
        span: Span,
        if_range: Option<&str>,
    ) -> Result<RangeBytes, HttpError> {
        let opened = self.open_range(url, span, if_range, Deadlines::default())?;
        let (expected, total, etag) = (opened.length(), opened.total, opened.etag.clone());
        let body = opened.body.read_all()?;
        let received = u64::try_from(body.len()).unwrap_or(u64::MAX);
        if received != expected {
            return Err(HttpError::Incomplete {
                label: url.to_owned(),
                received,
                expected,
            });
        }
        Ok(RangeBytes { body, total, etag })
    }

    pub(crate) fn download(
        &self,
        url: &str,
        dest: &Path,
        options: Download<'_>,
    ) -> Result<(), HttpError> {
        files::create_parent(dest)?;
        if options.checksum.is_some_and(|checksum| {
            digest::file_digest(dest, checksum.algorithm)
                .is_ok_and(|actual| checksum.accepts(&actual))
        }) {
            return Ok(());
        }
        let label = if options.label.is_empty() {
            dest.display().to_string()
        } else {
            options.label.to_owned()
        };
        let transfer = Transfer {
            http: self,
            url,
            tmp: files::with_suffix(
                dest,
                match options.if_interrupted {
                    IfInterrupted::StartOver => ".tmp",
                    IfInterrupted::Resume => ".part",
                },
            ),
            checksum: options.checksum,
            label,
            deadlines: Deadlines {
                idle: None,
                response: Some(options.response_timeout.unwrap_or(DOWNLOAD_RESPONSE)),
                total: None,
            },
            expected_size: options.expected_size,
            on_progress: options.on_progress,
        };
        let received = match options.if_interrupted {
            IfInterrupted::StartOver => transfer.run(),
            IfInterrupted::Resume => transfer.resumed(),
        };
        let done = received.and_then(|()| {
            files::sync_file(&transfer.tmp)?;
            Ok(files::rename(&transfer.tmp, dest)?)
        });
        if let Err(cause) = &done {
            if options.if_interrupted == IfInterrupted::StartOver {
                files::remove_file(&transfer.tmp)?;
            }
            if matches!(cause, HttpError::Digest { .. }) {
                files::remove_file(dest)?;
            }
        }
        done
    }

    fn request(
        &self,
        method: Method,
        url: &str,
        options: &RequestOptions,
        body: Option<Vec<u8>>,
    ) -> Result<HttpResponse, HttpError> {
        let opened = self.open(
            url,
            Request {
                method,
                headers: &options.headers,
                body,
                deadlines: options.deadlines,
            },
        )?;
        Ok(HttpResponse {
            status: opened.response.status().as_u16(),
            body: opened.read_all()?,
        })
    }

    fn open(&self, url: &str, request: Request<'_>) -> Result<BodyReader<'_>, HttpError> {
        let idle = if request.method == Method::HEAD {
            HEAD_IDLE
        } else if request.method == Method::POST {
            POST_IDLE
        } else {
            GET_IDLE
        };
        let watchdog = Watchdog::new(url, request.deadlines, idle);
        let wait = watchdog.wait(DeadlineKind::Response);
        let response = self
            .runtime
            .block_on(async { timeout(wait, self.follow(url, request)).await })
            .map_err(|elapsed| watchdog.expired(DeadlineKind::Response, elapsed))??;
        Ok(BodyReader {
            runtime: &self.runtime,
            response,
            watchdog,
            pending: Vec::new(),
            position: 0,
        })
    }

    async fn follow(&self, url: &str, request: Request<'_>) -> Result<Response, HttpError> {
        let mut target = Url::parse(url)
            .ok()
            .filter(|parsed| self.accepts(parsed))
            .ok_or_else(|| HttpError::Insecure(url.to_owned()))?;
        for _ in 0..=MAX_REDIRECTS {
            let mut sent = self.client.request(request.method.clone(), target.clone());
            for (name, value) in request.headers {
                sent = sent.header(name, value);
            }
            if let Some(body) = &request.body {
                sent = sent.body(body.clone());
            }
            let response = sent.send().await.map_err(|source| HttpError::Network {
                url: target.to_string(),
                source,
            })?;
            let location = header_text(response.headers(), &header::LOCATION);
            let moves =
                matches!(response.status().as_u16(), 301 | 302 | 307 | 308) && !location.is_empty();
            if !moves || request.method == Method::POST {
                return Ok(response);
            }
            target = target
                .join(&location)
                .ok()
                .filter(|next| self.accepts(next))
                .ok_or(HttpError::Insecure(location))?;
        }
        Err(HttpError::TooManyRedirects(target.to_string()))
    }

    fn accepts(&self, url: &Url) -> bool {
        url.scheme() == "https" || (!self.https_only && url.host_str() == Some("127.0.0.1"))
    }
}

struct Transfer<'run> {
    http: &'run HttpClient,
    url: &'run str,
    tmp: PathBuf,
    checksum: Option<Checksum<'run>>,
    label: String,
    deadlines: Deadlines,
    expected_size: Option<u64>,
    on_progress: Option<Progress<'run>>,
}

impl Transfer<'_> {
    fn run(&self) -> Result<(), HttpError> {
        let small = self
            .expected_size
            .is_some_and(|size| size < RANGED_DOWNLOAD_MIN_BYTES);
        if small || !self.ranged()? {
            self.http.retry(|| self.whole(), || {})?;
        }
        self.verify()
    }

    fn resumed(&self) -> Result<(), HttpError> {
        let kept = files::size(&self.tmp).unwrap_or(0);
        self.http.retry(|| self.rest(), || {})?;
        let mut verified = self.verify();
        if kept > 0 && matches!(verified, Err(HttpError::Digest { .. })) {
            files::remove_file(&self.tmp)?;
            self.http.retry(|| self.rest(), || {})?;
            verified = self.verify();
        }
        if matches!(verified, Err(HttpError::Digest { .. })) {
            files::remove_file(&self.tmp)?;
        }
        verified
    }

    fn rest(&self) -> Result<(), HttpError> {
        let kept = files::size(&self.tmp).unwrap_or(0);
        if kept == 0 {
            return self.whole();
        }
        let first = Span::Slice { start: 0, end: 0 };
        let total = match self.http.open_range(self.url, first, None, self.deadlines) {
            Err(HttpError::RangeUnsupported(_)) => return self.whole(),
            opened => opened?.total,
        };
        if kept == total {
            return Ok(());
        }
        if kept > total {
            return self.whole();
        }
        let missing = Span::Slice {
            start: kept,
            end: total.saturating_sub(1),
        };
        let mut received = kept;
        self.part(missing, None, |count| {
            received = received.saturating_add(count);
            self.report(received, total);
        })
    }

    fn verify(&self) -> Result<(), HttpError> {
        let Some(checksum) = self.checksum else {
            return Ok(());
        };
        let actual = digest::file_digest(&self.tmp, checksum.algorithm)?;
        if checksum.accepts(&actual) {
            return Ok(());
        }
        Err(HttpError::Digest {
            algorithm: checksum.algorithm,
            label: self.label.clone(),
            expected: checksum.expected.to_owned(),
            actual,
        })
    }

    fn ranged(&self) -> Result<bool, HttpError> {
        let first = Span::Slice { start: 0, end: 0 };
        let probed = self.http.retry(
            || {
                self.http
                    .open_range(self.url, first, None, self.deadlines)
                    .map(|probe| (probe.total, probe.etag))
            },
            || {},
        );
        let (size, etag) = match probed {
            Err(cause) if cause.refuses_ranges() => return Ok(false),
            probed => probed?,
        };
        if size < RANGED_DOWNLOAD_MIN_BYTES || !is_strong_etag(&etag) {
            return Ok(false);
        }
        File::create(&self.tmp)
            .and_then(|file| file.set_len(size))
            .at(&self.tmp)?;
        let if_range = self.checksum.is_none().then_some(etag.as_str());
        let received = AtomicU64::new(0);
        let failures = Mutex::new(Vec::new());
        thread::scope(|scope| {
            for span in byte_ranges(size, RANGED_DOWNLOAD_PARTS) {
                let (received, failures) = (&received, &failures);
                scope.spawn(move || {
                    let own = Cell::new(0);
                    let fetched = self.http.retry(
                        || {
                            self.part(span, if_range, |count| {
                                own.set(u64::saturating_add(own.get(), count));
                                let done = received
                                    .fetch_add(count, Ordering::Relaxed)
                                    .saturating_add(count);
                                self.report(done, size);
                            })
                        },
                        || {
                            received.fetch_sub(own.take(), Ordering::Relaxed);
                        },
                    );
                    if let Err(cause) = fetched {
                        locked(failures).push(cause);
                    }
                });
            }
        });
        let mut failures = mem::take(&mut *locked(&failures));
        if failures
            .iter()
            .any(|failure| matches!(failure, HttpError::Changed(_)))
        {
            return Err(HttpError::Changed(self.label.clone()));
        }
        if failures.iter().all(HttpError::refuses_ranges) {
            return Ok(failures.is_empty());
        }
        failures.retain(|failure| !failure.refuses_ranges());
        failures.pop().map_or(Ok(true), Err)
    }

    fn part(
        &self,
        span: Span,
        if_range: Option<&str>,
        on_bytes: impl FnMut(u64),
    ) -> Result<(), HttpError> {
        let opened = self
            .http
            .open_range(self.url, span, if_range, self.deadlines)?;
        let (start, expected) = (opened.start, opened.length());
        let mut out = OpenOptions::new()
            .write(true)
            .open(&self.tmp)
            .at(&self.tmp)?;
        out.seek(SeekFrom::Start(start)).at(&self.tmp)?;
        self.pipe(opened.body, out, expected, on_bytes)
    }

    fn whole(&self) -> Result<(), HttpError> {
        let opened = self.http.open(
            self.url,
            Request {
                method: Method::GET,
                headers: &[],
                body: None,
                deadlines: self.deadlines,
            },
        )?;
        let opened = opened.accepted(&self.label)?;
        let total = header_text(opened.response.headers(), &header::CONTENT_LENGTH)
            .parse()
            .unwrap_or(0);
        let out = File::create(&self.tmp).at(&self.tmp)?;
        let mut received: u64 = 0;
        self.pipe(opened, out, total, |count| {
            received = received.saturating_add(count);
            self.report(received, total);
        })
    }

    fn pipe(
        &self,
        mut body: BodyReader<'_>,
        mut out: File,
        expected: u64,
        mut on_bytes: impl FnMut(u64),
    ) -> Result<(), HttpError> {
        let mut received: u64 = 0;
        while let Some(chunk) = body.next_chunk()? {
            out.write_all(&chunk).at(&self.tmp)?;
            let count = u64::try_from(chunk.len()).unwrap_or(0);
            received = received.saturating_add(count);
            on_bytes(count);
        }
        if received < expected {
            return Err(HttpError::Incomplete {
                label: self.label.clone(),
                received,
                expected,
            });
        }
        Ok(())
    }

    fn report(&self, done: u64, total: u64) {
        if let Some(on_progress) = self.on_progress
            && total > 0
        {
            on_progress(fraction(done, total));
        }
    }
}

fn header_text(headers: &HeaderMap, name: &HeaderName) -> String {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned()
}

fn content_range(value: &str) -> Option<(u64, u64, u64)> {
    let (span, total) = value.trim_end().strip_prefix("bytes ")?.split_once('/')?;
    let (start, end) = span.split_once('-')?;
    Some((start.parse().ok()?, end.parse().ok()?, total.parse().ok()?))
}

fn byte_ranges(size: u64, parts: u64) -> Vec<Span> {
    let step = size.div_ceil(parts.max(1)).max(1);
    let mut spans = Vec::new();
    let mut start: u64 = 0;
    while start < size {
        let next = start.saturating_add(step).min(size);
        spans.push(Span::Slice {
            start,
            end: next.saturating_sub(1),
        });
        start = next;
    }
    spans
}

#[cfg(test)]
pub(crate) mod test_server {
    use std::collections::HashMap;
    use std::io::{self, BufRead, BufReader, Read, Write};
    use std::net::{Shutdown, TcpListener};
    use std::sync::Arc;
    use std::thread;

    #[derive(Debug, Clone)]
    pub(crate) struct Seen {
        pub(crate) method: String,
        pub(crate) path: String,
        pub(crate) headers: HashMap<String, String>,
        pub(crate) body: Vec<u8>,
    }

    #[derive(Debug, Clone, Default)]
    pub(crate) struct Reply {
        pub(crate) status: u16,
        pub(crate) headers: Vec<(&'static str, String)>,
        pub(crate) body: Vec<u8>,
        pub(crate) announced: Option<usize>,
    }

    impl Reply {
        pub(crate) fn ok(body: impl Into<Vec<u8>>) -> Self {
            Self {
                status: 200,
                body: body.into(),
                ..Self::default()
            }
        }

        pub(crate) fn status(status: u16) -> Self {
            Self {
                status,
                ..Self::default()
            }
        }

        pub(crate) fn header(mut self, name: &'static str, value: impl Into<String>) -> Self {
            self.headers.push((name, value.into()));
            self
        }

        pub(crate) fn ranged(seen: &Seen, body: &[u8], etag: &str) -> Self {
            let honoured = seen
                .headers
                .get("if-range")
                .is_none_or(|expected| expected == etag);
            let last = body.len().saturating_sub(1);
            let span = seen
                .headers
                .get("range")
                .filter(|_| honoured)
                .and_then(|range| range.strip_prefix("bytes="))
                .and_then(|range| range.split_once('-'))
                .map(|(from, to)| match from {
                    "" => (body.len().saturating_sub(to.parse().unwrap()), last),
                    from => (
                        from.parse().unwrap(),
                        to.parse::<usize>().unwrap().min(last),
                    ),
                });
            match span {
                None => Self::ok(body).header("ETag", etag),
                Some((start, end)) => Self {
                    status: 206,
                    body: body[start..=end].to_vec(),
                    ..Self::default()
                }
                .header("ETag", etag)
                .header(
                    "Content-Range",
                    format!("bytes {start}-{end}/{}", body.len()),
                ),
            }
        }
    }

    pub(crate) fn serve(handler: impl Fn(&Seen) -> Reply + Send + Sync + 'static) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let handler = Arc::new(handler);
        thread::spawn(move || {
            for stream in listener.incoming().map_while(Result::ok) {
                let handler = Arc::clone(&handler);
                thread::spawn(move || {
                    let mut reader = BufReader::new(stream.try_clone().unwrap());
                    let mut stream = stream;
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 {
                        return;
                    }
                    let mut first = line.split(' ');
                    let (method, path) = (
                        first.next().unwrap().to_owned(),
                        first.next().unwrap().to_owned(),
                    );
                    let mut headers = HashMap::new();
                    loop {
                        let mut header = String::new();
                        reader.read_line(&mut header).unwrap();
                        let Some((name, value)) = header.trim_end().split_once(": ") else {
                            break;
                        };
                        headers.insert(name.to_lowercase(), value.to_owned());
                    }
                    let length = headers
                        .get("content-length")
                        .map_or(0, |length| length.parse().unwrap());
                    let mut body = vec![0; length];
                    reader.read_exact(&mut body).unwrap();
                    let seen = Seen {
                        method,
                        path,
                        headers,
                        body,
                    };
                    let reply = handler(&seen);
                    let mut head = format!(
                        "HTTP/1.1 {} X\r\nConnection: close\r\nContent-Length: {}\r\n",
                        reply.status,
                        reply.announced.unwrap_or(reply.body.len())
                    );
                    for (name, value) in &reply.headers {
                        head.extend([*name, ": ", value, "\r\n"]);
                    }
                    head.push_str("\r\n");
                    drop(stream.write_all(head.as_bytes()));
                    if seen.method != "HEAD" {
                        drop(stream.write_all(&reply.body));
                    }
                    drop(stream.shutdown(Shutdown::Write));
                    drop(io::copy(&mut reader, &mut io::sink()));
                });
            }
        });
        origin
    }
}

#[cfg(test)]
mod tests {
    use super::test_server::{Reply, Seen, serve};
    use super::*;
    use std::fs;
    use std::sync::Arc;
    use std::sync::atomic::AtomicUsize;

    const BIG: usize = 9 * 1024 * 1024;

    fn varied(length: usize) -> Vec<u8> {
        (0..=250_u8).rev().cycle().take(length).collect()
    }

    fn fetch(origin: &str, options: Download<'_>) -> (tempfile::TempDir, Result<(), HttpError>) {
        let dir = tempfile::tempdir().unwrap();
        let done = HttpClient::for_local_tests().download(
            &format!("{origin}/f"),
            &dir.path().join("f"),
            options,
        );
        (dir, done)
    }

    #[test]
    fn a_wrong_digest_leaves_no_file() {
        let origin = serve(|_: &Seen| Reply::ok("archive"));
        let (dir, done) = fetch(
            &origin,
            Download {
                checksum: Checksum::sha256("00"),
                label: "Java 21",
                ..Download::default()
            },
        );
        assert!(matches!(
            done,
            Err(HttpError::Digest {
                algorithm: Algorithm::Sha256,
                ..
            })
        ));
        assert_eq!(files::names_in(dir.path()), [""; 0]);
    }

    fn resume(origin: &str, kept: &[u8], sha256: &str) -> (Vec<String>, Result<(), HttpError>) {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("f.part"), kept).unwrap();
        let done = HttpClient::for_local_tests().download(
            &format!("{origin}/f"),
            &dir.path().join("f"),
            Download {
                checksum: Checksum::sha256(sha256),
                if_interrupted: IfInterrupted::Resume,
                ..Download::default()
            },
        );
        (files::names_in(dir.path()), done)
    }

    #[test]
    fn an_interrupted_download_only_asks_for_the_missing_bytes() {
        let ranges = Arc::new(Mutex::new(Vec::new()));
        let asked = Arc::clone(&ranges);
        let origin = serve(move |seen: &Seen| {
            asked.lock().unwrap().push(seen.headers["range"].clone());
            Reply::ranged(seen, b"archive", "\"a\"")
        });
        let (names, done) = resume(&origin, b"arch", &digest::sha256_hex(b"archive"));
        done.unwrap();
        assert_eq!(names, ["f"]);
        assert_eq!(*ranges.lock().unwrap(), ["bytes=0-0", "bytes=4-6"]);
    }

    #[test]
    fn a_kept_part_of_another_file_is_thrown_away_and_fetched_again() {
        let origin = serve(|seen: &Seen| {
            if seen.headers.contains_key("range") {
                Reply::ranged(seen, b"archive", "\"a\"")
            } else {
                Reply::ok("archive")
            }
        });
        let (names, done) = resume(&origin, b"vieu", &digest::sha256_hex(b"archive"));
        done.unwrap();
        assert_eq!(names, ["f"]);
    }

    #[test]
    fn a_corrupted_resumable_download_leaves_no_file() {
        let origin = serve(|_: &Seen| Reply::ok("archive"));
        let (names, done) = resume(&origin, b"", "00");
        assert!(matches!(done, Err(HttpError::Digest { .. })));
        assert_eq!(names, [""; 0]);
    }

    #[test]
    fn a_cut_download_keeps_what_it_received() {
        let origin = serve(|_: &Seen| Reply::status(503));
        let (names, done) = resume(&origin, b"arch", "00");
        assert!(done.is_err());
        assert_eq!(names, ["f.part"]);
    }

    #[test]
    fn a_right_digest_is_kept_whatever_its_case() {
        let origin = serve(|_: &Seen| Reply::ok("archive"));
        let sha256 = digest::sha256_hex(b"archive").to_uppercase();
        let (dir, done) = fetch(
            &origin,
            Download {
                checksum: Checksum::sha256(&sha256),
                ..Download::default()
            },
        );
        done.unwrap();
        assert_eq!(fs::read(dir.path().join("f")).unwrap(), b"archive");
    }

    #[test]
    fn a_large_file_is_fetched_in_ranges_and_assembled() {
        let body = Arc::new(varied(BIG));
        let served = Arc::clone(&body);
        let origin = serve(move |seen| {
            assert!(seen.headers.contains_key("range"));
            Reply::ranged(seen, &served, "\"v1\"")
        });
        let (dir, done) = fetch(&origin, Download::default());
        done.unwrap();
        assert_eq!(fs::read(dir.path().join("f")).unwrap(), *body);
    }

    #[test]
    fn a_file_republished_during_the_download_is_refused() {
        let body = varied(BIG);
        let origin = serve(move |seen| {
            let probe = seen
                .headers
                .get("range")
                .is_some_and(|range| range == "bytes=0-0");
            Reply::ranged(seen, &body, if probe { "\"v1\"" } else { "\"v2\"" })
        });
        let (dir, done) = fetch(&origin, Download::default());
        assert!(matches!(done, Err(HttpError::Changed(_))));
        assert_eq!(files::names_in(dir.path()), [""; 0]);
    }

    #[test]
    fn a_failing_range_is_tried_again() {
        let body = Arc::new(varied(BIG));
        let served = Arc::clone(&body);
        let failures = AtomicUsize::new(0);
        let origin = serve(move |seen| {
            let mut reply = Reply::ranged(seen, &served, "\"v1\"");
            if reply.body.len() > 1 && failures.fetch_add(1, Ordering::Relaxed) == 0 {
                reply.announced = Some(reply.body.len());
                reply.body.truncate(10);
            }
            reply
        });
        let (dir, done) = fetch(&origin, Download::default());
        done.unwrap();
        assert_eq!(fs::read(dir.path().join("f")).unwrap(), *body);
    }

    #[test]
    fn retries_wait_longer_each_time_and_obey_the_server() {
        let second = Duration::from_secs(1);
        let waits = [1, 2, 3].map(|failed| retry_delay(second, failed, None).as_secs());
        assert_eq!(waits, [1, 2, 4]);
        let asked = |seconds| retry_delay(second, 1, Some(Duration::from_secs(seconds)));
        assert_eq!(asked(12).as_secs(), 12);
        assert_eq!(asked(3600), MAX_RETRY_DELAY);
    }

    #[test]
    fn a_busy_server_is_asked_again() {
        let calls = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&calls);
        let origin = serve(move |_| match counted.fetch_add(1, Ordering::Relaxed) {
            0 => Reply::status(429).header("Retry-After", "0"),
            _ => Reply::ok("archive"),
        });
        let small = Download {
            expected_size: Some(7),
            ..Download::default()
        };
        let (dir, done) = fetch(&origin, small);
        done.unwrap();
        assert_eq!(fs::read(dir.path().join("f")).unwrap(), b"archive");
        assert_eq!(calls.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn redirects_are_followed_but_never_out_of_https() {
        let origin = serve(|seen: &Seen| match seen.path.as_str() {
            "/a" => Reply::status(302).header("Location", "/b"),
            "/b" => Reply::ok("fin"),
            "/loop" => Reply::status(302).header("Location", "/loop"),
            _ => Reply::status(302).header("Location", "http://example.invalid/"),
        });
        let http = HttpClient::for_local_tests();
        let options = RequestOptions::default();
        assert_eq!(
            http.get_text(&format!("{origin}/a"), &options).unwrap(),
            "fin"
        );
        assert!(matches!(
            http.get(&format!("{origin}/loop"), &options),
            Err(HttpError::TooManyRedirects(_))
        ));
        assert!(matches!(
            http.get(&format!("{origin}/c"), &options),
            Err(HttpError::Insecure(_))
        ));
        let strict = HttpClient::new("1.0.0").unwrap();
        assert!(matches!(
            strict.get(&origin, &options),
            Err(HttpError::Insecure(_))
        ));
    }

    #[test]
    fn a_silent_server_ends_in_a_timeout() {
        let origin = serve(|_: &Seen| {
            thread::sleep(Duration::from_secs(5));
            Reply::ok("")
        });
        let options = RequestOptions {
            deadlines: Deadlines {
                idle: Some(Duration::from_millis(50)),
                ..Deadlines::default()
            },
            ..RequestOptions::default()
        };
        assert!(matches!(
            HttpClient::for_local_tests().get(&origin, &options),
            Err(HttpError::Timeout {
                kind: DeadlineKind::Response,
                ..
            })
        ));
    }

    #[test]
    fn a_json_post_announces_its_type() {
        let origin = serve(|seen: &Seen| {
            assert_eq!(seen.method, "POST");
            assert_eq!(seen.headers["content-type"], "application/json");
            Reply::ok(seen.body.clone())
        });
        let sent = serde_json::json!({"a": 1});
        let response = HttpClient::for_local_tests()
            .post_json(&origin, &sent, &RequestOptions::default())
            .unwrap();
        assert_eq!(response.json::<serde_json::Value>(), Some(sent));
    }

    #[test]
    fn ranges_cover_the_file_once() {
        assert_eq!(
            byte_ranges(10, 4),
            [(0, 2), (3, 5), (6, 8), (9, 9)].map(|(start, end)| Span::Slice { start, end })
        );
        assert!((fraction(1, 2) - 0.5).abs() < f64::EPSILON);
    }
}
