use url::Url;

use crate::shared::identity::WEBSITE_HOST;
use crate::shared::pattern::Pattern;

const SLUG_MAX: usize = 64;

static BACKGROUND_IMAGE: Pattern =
    Pattern::new(r#"background-image\s*:\s*url\(\s*["']?([^"')]+)["']?\s*\)"#);

/// Whether a text names a wiki page: lowercase letters, digits and hyphens.
pub fn is_slug(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= SLUG_MAX
        && text
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

pub(super) fn slug_of(url: &Url) -> Option<String> {
    if url.scheme() != "https" || url.host_str() != Some(WEBSITE_HOST) {
        return None;
    }
    let rest = url.path().strip_prefix("/wiki/")?;
    let slug = rest.strip_suffix('/').unwrap_or(rest);
    is_slug(slug).then(|| slug.to_owned())
}

pub(super) fn site_image(raw: &str, page: &Url) -> Option<String> {
    if raw.is_empty() {
        return None;
    }
    let url = page.join("/").ok()?.join(raw).ok()?;
    let on_the_site =
        url.scheme() == "https" && url.host_str() == Some(WEBSITE_HOST) && url.port().is_none();
    on_the_site.then(|| url.to_string())
}

pub(super) fn background_image(style: &str, page: &Url) -> Option<String> {
    let found = BACKGROUND_IMAGE.captures(style)?;
    site_image(found.get(1)?.as_str(), page)
}
