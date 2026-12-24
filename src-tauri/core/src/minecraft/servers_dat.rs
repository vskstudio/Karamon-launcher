use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::str;

use flate2::read::GzDecoder;
use thiserror::Error;

use crate::shared::durable_file::DurableFileError;
use crate::shared::files;
use crate::shared::identity::PUBLIC_SERVER_HOST;

const TAG_END: u8 = 0;
const TAG_BYTE: u8 = 1;
const TAG_SHORT: u8 = 2;
const TAG_INT: u8 = 3;
const TAG_LONG: u8 = 4;
const TAG_FLOAT: u8 = 5;
const TAG_DOUBLE: u8 = 6;
const TAG_BYTE_ARRAY: u8 = 7;
const TAG_STRING: u8 = 8;
const TAG_LIST: u8 = 9;
const TAG_COMPOUND: u8 = 10;
const TAG_INT_ARRAY: u8 = 11;
const TAG_LONG_ARRAY: u8 = 12;
const DEEPEST_TAG: usize = 512;
const GZIP_MAGIC: [u8; 2] = [0x1f, 0x8b];
const LOCAL_HOSTS: &[&str] = &["localhost", "127.0.0.1"];
const TUNNEL_SUFFIX_USED_BEFORE: &str = ".ply.gg";

#[derive(Debug, Error)]
enum NbtError {
    #[error("fichier NBT tronqué")]
    Truncated,
    #[error("longueur NBT négative")]
    NegativeLength,
    #[error("type NBT inconnu {0}")]
    UnknownType(u8),
    #[error("fichier NBT trop imbriqué")]
    TooDeep,
    #[error("texte NBT trop long")]
    TooLong,
    #[error("servers.dat ne commence pas par un compound NBT")]
    NotACompound,
    #[error("liste de serveurs inattendue")]
    UnexpectedList,
    #[error(transparent)]
    Gzip(#[from] io::Error),
}

#[derive(Debug, Clone)]
struct ServerEntry {
    ip: String,
    name: String,
    payload: Vec<u8>,
}

#[derive(Debug, Default)]
struct ServerList {
    servers: Vec<ServerEntry>,
    other_root_tags: Vec<u8>,
}

#[derive(Debug)]
pub(super) struct ServersDat {
    path: PathBuf,
}

impl ServersDat {
    pub(super) fn new(dir: &Path) -> Self {
        Self {
            path: dir.join("servers.dat"),
        }
    }

    pub(super) fn ensure_dev_server(&self, name: &str) -> Result<(), DurableFileError> {
        self.ensure_server("localhost", &dev_server_name(name), true)
    }

    pub(super) fn ensure_server(
        &self,
        ip: &str,
        name: &str,
        keep_local: bool,
    ) -> Result<(), DurableFileError> {
        let mut list = self.read()?;
        let target = host_of(ip);
        let before = list.servers.len();
        if !keep_local {
            list.servers.retain(|server| {
                host_of(&server.ip) == target || !is_karamon_leftover(server, name)
            });
        }
        if !list
            .servers
            .iter()
            .any(|server| host_of(&server.ip) == target)
        {
            let added = new_entry(ip, name).map_err(|cause| self.unreadable(&cause.to_string()))?;
            list.servers.insert(0, added);
        } else if list.servers.len() == before {
            return Ok(());
        }
        let encoded = encode(&list).map_err(|cause| self.unreadable(&cause.to_string()))?;
        files::write_atomic(&self.path, &encoded)?;
        Ok(())
    }

    fn read(&self) -> Result<ServerList, DurableFileError> {
        match files::read(&self.path) {
            Ok(raw) => decode(&raw).map_err(|cause| self.unreadable(&cause.to_string())),
            Err(cause) if cause.is_missing() => Ok(ServerList::default()),
            Err(cause) => Err(self.unreadable(&cause.to_string())),
        }
    }

    fn unreadable(&self, reason: &str) -> DurableFileError {
        DurableFileError::Unreadable {
            name: files::file_name(&self.path),
            reason: reason.to_owned(),
        }
    }
}

struct NbtReader<'data> {
    rest: &'data [u8],
}

impl<'data> NbtReader<'data> {
    fn take(&mut self, bytes: usize) -> Result<&'data [u8], NbtError> {
        let (taken, rest) = self
            .rest
            .split_at_checked(bytes)
            .ok_or(NbtError::Truncated)?;
        self.rest = rest;
        Ok(taken)
    }

    fn array<const SIZE: usize>(&mut self) -> Result<[u8; SIZE], NbtError> {
        let (taken, rest) = self.rest.split_first_chunk().ok_or(NbtError::Truncated)?;
        self.rest = rest;
        Ok(*taken)
    }

    fn byte(&mut self) -> Result<u8, NbtError> {
        self.array().map(|[byte]: [u8; 1]| byte)
    }

    fn string(&mut self) -> Result<&'data [u8], NbtError> {
        let length = u16::from_be_bytes(self.array()?);
        self.take(length.into())
    }

    fn count(&mut self) -> Result<usize, NbtError> {
        let count = i32::from_be_bytes(self.array()?);
        usize::try_from(count).or(Err(NbtError::NegativeLength))
    }

    fn since(&self, start: &'data [u8]) -> &'data [u8] {
        start
            .get(..start.len().saturating_sub(self.rest.len()))
            .unwrap_or_default()
    }

    fn skip_payload(&mut self, tag: u8, depth: usize) -> Result<(), NbtError> {
        let deeper = depth.checked_sub(1).ok_or(NbtError::TooDeep)?;
        let bytes = match tag {
            TAG_BYTE => 1,
            TAG_SHORT => 2,
            TAG_INT | TAG_FLOAT => 4,
            TAG_LONG | TAG_DOUBLE => 8,
            TAG_BYTE_ARRAY => self.count()?,
            TAG_INT_ARRAY => self.count()?.saturating_mul(4),
            TAG_LONG_ARRAY => self.count()?.saturating_mul(8),
            TAG_STRING => {
                self.string()?;
                0
            }
            TAG_LIST => {
                let element = self.byte()?;
                for _ in 0..self.count()? {
                    self.skip_payload(element, deeper)?;
                }
                0
            }
            TAG_COMPOUND => {
                self.each_tag(|reader, inner, _| reader.skip_payload(inner, deeper))?;
                0
            }
            unknown => return Err(NbtError::UnknownType(unknown)),
        };
        self.take(bytes)?;
        Ok(())
    }

    fn each_tag(
        &mut self,
        mut on_tag: impl FnMut(&mut Self, u8, &'data [u8]) -> Result<(), NbtError>,
    ) -> Result<(), NbtError> {
        loop {
            let tag = self.byte()?;
            if tag == TAG_END {
                return Ok(());
            }
            let name = self.string()?;
            on_tag(self, tag, name)?;
        }
    }

    fn servers(&mut self) -> Result<Vec<ServerEntry>, NbtError> {
        let element = self.byte()?;
        let count = self.count()?;
        if count > 0 && element != TAG_COMPOUND {
            return Err(NbtError::UnexpectedList);
        }
        let mut servers = Vec::new();
        for _ in 0..count {
            let start = self.rest;
            let (mut ip, mut name) = (String::new(), String::new());
            self.each_tag(|reader, tag, key| {
                if tag != TAG_STRING {
                    return reader.skip_payload(tag, DEEPEST_TAG);
                }
                let value = String::from_utf8_lossy(reader.string()?).into_owned();
                match str::from_utf8(key) {
                    Ok("ip") => ip = value,
                    Ok("name") => name = value,
                    _ => {}
                }
                Ok(())
            })?;
            if !ip.is_empty() {
                servers.push(ServerEntry {
                    ip,
                    name,
                    payload: self.since(start).to_vec(),
                });
            }
        }
        Ok(servers)
    }
}

fn decode(raw: &[u8]) -> Result<ServerList, NbtError> {
    let mut unzipped = Vec::new();
    let data = if raw.starts_with(&GZIP_MAGIC) {
        GzDecoder::new(raw).read_to_end(&mut unzipped)?;
        &unzipped
    } else {
        raw
    };
    let mut reader = NbtReader { rest: data };
    if reader.byte()? != TAG_COMPOUND {
        return Err(NbtError::NotACompound);
    }
    reader.string()?;
    let mut list = ServerList::default();
    loop {
        let start = reader.rest;
        let tag = reader.byte()?;
        if tag == TAG_END {
            return Ok(list);
        }
        let name = reader.string()?;
        if tag == TAG_LIST && name == b"servers" {
            list.servers = reader.servers()?;
        } else {
            reader.skip_payload(tag, DEEPEST_TAG)?;
            list.other_root_tags.extend_from_slice(reader.since(start));
        }
    }
}

fn encode(list: &ServerList) -> Result<Vec<u8>, NbtError> {
    let mut out = vec![TAG_COMPOUND, 0, 0];
    out.extend_from_slice(&list.other_root_tags);
    push_name(&mut out, TAG_LIST, "servers")?;
    out.push(TAG_COMPOUND);
    let count = i32::try_from(list.servers.len()).or(Err(NbtError::TooLong))?;
    out.extend_from_slice(&count.to_be_bytes());
    for server in &list.servers {
        out.extend_from_slice(&server.payload);
    }
    out.push(TAG_END);
    Ok(out)
}

fn new_entry(ip: &str, name: &str) -> Result<ServerEntry, NbtError> {
    let mut payload = Vec::new();
    push_name(&mut payload, TAG_STRING, "ip")?;
    push_text(&mut payload, ip)?;
    push_name(&mut payload, TAG_STRING, "name")?;
    push_text(&mut payload, name)?;
    push_name(&mut payload, TAG_BYTE, "acceptTextures")?;
    payload.extend_from_slice(&[1, TAG_END]);
    Ok(ServerEntry {
        ip: ip.to_owned(),
        name: name.to_owned(),
        payload,
    })
}

fn push_name(out: &mut Vec<u8>, tag: u8, name: &str) -> Result<(), NbtError> {
    out.push(tag);
    push_text(out, name)
}

fn push_text(out: &mut Vec<u8>, text: &str) -> Result<(), NbtError> {
    let length = u16::try_from(text.len()).or(Err(NbtError::TooLong))?;
    out.extend_from_slice(&length.to_be_bytes());
    out.extend_from_slice(text.as_bytes());
    Ok(())
}

fn host_of(ip: &str) -> String {
    ip.split(':').next().unwrap_or_default().to_lowercase()
}

fn dev_server_name(name: &str) -> String {
    format!("{name} (local)")
}

fn is_karamon_leftover(server: &ServerEntry, name: &str) -> bool {
    let host = host_of(&server.ip);
    host == PUBLIC_SERVER_HOST
        || (host.ends_with(TUNNEL_SUFFIX_USED_BEFORE) && server.name == name)
        || (LOCAL_HOSTS.contains(&host.as_str()) && server.name == dev_server_name(name))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::Write;

    use flate2::Compression;
    use flate2::write::GzEncoder;

    use super::*;

    fn listing(servers: &[(&str, &str)], other_root_tags: &[u8]) -> Vec<u8> {
        encode(&ServerList {
            servers: servers
                .iter()
                .map(|(ip, name)| new_entry(ip, name).unwrap())
                .collect(),
            other_root_tags: other_root_tags.to_vec(),
        })
        .unwrap()
    }

    fn after(before: Option<&[u8]>, dev: bool) -> (Result<(), DurableFileError>, Vec<u8>) {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("servers.dat");
        if let Some(before) = before {
            fs::write(&file, before).unwrap();
        }
        let servers = ServersDat::new(dir.path());
        let result = servers
            .ensure_server("play.karamon.fr", "Karamon", dev)
            .and_then(|()| {
                if dev {
                    servers.ensure_dev_server("Karamon")
                } else {
                    Ok(())
                }
            });
        (result, fs::read(file).unwrap())
    }

    fn addresses(raw: &[u8]) -> Vec<String> {
        decode(raw)
            .unwrap()
            .servers
            .into_iter()
            .map(|server| server.ip)
            .collect()
    }

    #[test]
    fn a_missing_list_is_created_with_textures_accepted() {
        let (result, raw) = after(None, false);
        result.unwrap();
        let expected = b"\x0a\0\0\x09\0\x07servers\x0a\0\0\0\x01\x08\0\x02ip\0\x0fplay.karamon.fr\x08\0\x04name\0\x07Karamon\x01\0\x0eacceptTextures\x01\0\0";
        assert_eq!(raw, expected);
    }

    #[test]
    fn the_servers_of_the_player_stay_and_the_old_addresses_go() {
        let before = listing(
            &[
                ("mc.ami.fr", "Ami"),
                ("karamon.fr", "Karamon"),
                ("abc.ply.gg:1234", "Karamon"),
                ("ami.ply.gg", "Serveur d'un ami"),
                ("localhost", "Karamon (local)"),
                ("127.0.0.1", "Mon monde"),
            ],
            b"\x03\0\x01v\0\0\0\x07",
        );
        let (result, raw) = after(Some(&before), false);
        result.unwrap();
        assert_eq!(
            addresses(&raw),
            ["play.karamon.fr", "mc.ami.fr", "ami.ply.gg", "127.0.0.1"]
        );
        assert_eq!(
            decode(&raw).unwrap().other_root_tags,
            b"\x03\0\x01v\0\0\0\x07"
        );
    }

    #[test]
    fn a_list_already_right_is_not_rewritten() {
        let mut zipped = GzEncoder::new(Vec::new(), Compression::default());
        zipped
            .write_all(&listing(&[("play.karamon.fr:25565", "K")], b""))
            .unwrap();
        let before = zipped.finish().unwrap();
        let (result, raw) = after(Some(&before), false);
        result.unwrap();
        assert_eq!(raw, before);
    }

    #[test]
    fn the_dev_mode_adds_the_local_server() {
        let (result, raw) = after(None, true);
        result.unwrap();
        assert_eq!(addresses(&raw), ["localhost", "play.karamon.fr"]);
    }

    #[test]
    fn a_broken_list_is_left_as_it_is() {
        let whole = listing(&[("mc.ami.fr", "Ami")], b"");
        let cut = whole.split_last().unwrap().1;
        let nested = [b"\x0a\0\0".as_slice(), &b"\x0a\0\0".repeat(5000)].concat();
        for broken in [cut, b"texte", nested.as_slice()] {
            let (result, raw) = after(Some(broken), false);
            result.unwrap_err();
            assert_eq!(raw, broken);
        }
    }
}
