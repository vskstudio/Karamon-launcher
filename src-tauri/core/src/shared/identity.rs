pub(crate) const LAUNCHER_NAME: &str = "KaramonLauncher";
pub(crate) const PROFILE_NAME: &str = "Karamon";
pub(crate) const WEBSITE_URL: &str = "https://karamon.fr";
pub const REPORTS_URL: &str = "https://karamon.fr/panel/api/launcher/reports";
pub(crate) const SHOP_API_URL: &str = "https://karamon.fr/api/shop";
pub(crate) const WIKI_URL: &str = "https://karamon.fr/wiki";
pub(crate) const WEBSITE_HOST: &str = "karamon.fr";
pub(crate) const DISCORD_URL: &str = "https://discord.gg/karamon";
pub(crate) const PUBLIC_SERVER_HOST: &str = "karamon.fr";
pub(crate) const SERVER_HOST: &str = "play.karamon.fr";
pub(crate) const SERVER_PORT: u16 = 25565;
pub const JAVA_MAJOR: u32 = 21;
pub(crate) const CLIENT_DISABLED_JAR_REASON: &str = "Java 21";
pub(crate) const DEFAULT_MEMORY_MB: u32 = 12288;
pub(crate) const SKIN_MAX_BYTES_ACCEPTED_BY_KARAMON_MOD: usize = 32 * 1024;

#[cfg(test)]
mod tests {
    use super::*;

    const INTERFACE_IDENTITY: &str = include_str!("../../../../src/shared/Karamon.ts");

    #[test]
    fn the_identity_is_the_one_the_interface_shows() {
        for line in [
            format!("const WEBSITE_URL = '{WEBSITE_URL}';"),
            format!("'{DISCORD_URL}'"),
            "wikiUrl: `${WEBSITE_URL}/wiki`".to_owned(),
            format!("websiteHost: '{WEBSITE_HOST}'"),
            format!("const SERVER_PORT = {SERVER_PORT};"),
            format!("const JAVA_MAJOR = {JAVA_MAJOR};"),
            format!("host: '{SERVER_HOST}'"),
            format!("defaultMemoryMb: {DEFAULT_MEMORY_MB}"),
        ] {
            assert!(INTERFACE_IDENTITY.contains(&line), "{line}");
        }
        assert_eq!(
            REPORTS_URL,
            format!("{WEBSITE_URL}/panel/api/launcher/reports")
        );
        assert_eq!(SHOP_API_URL, format!("{WEBSITE_URL}/api/shop"));
        assert_eq!(WIKI_URL, format!("{WEBSITE_URL}/wiki"));
        assert_eq!(CLIENT_DISABLED_JAR_REASON, format!("Java {JAVA_MAJOR}"));
    }
}
