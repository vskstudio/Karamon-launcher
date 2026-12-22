pub const LAUNCHER_NAME: &str = "KaramonLauncher";
pub const PROFILE_NAME: &str = "Karamon";
pub const WEBSITE_URL: &str = "https://karamon.fr";
pub const REPORTS_URL: &str = "https://karamon.fr/panel/api/launcher/reports";
pub const SHOP_API_URL: &str = "https://karamon.fr/api/shop";
pub const WIKI_URL: &str = "https://karamon.fr/wiki";
pub const WEBSITE_HOST: &str = "karamon.fr";
pub const DISCORD_URL: &str = "https://discord.gg/karamon";
pub const PUBLIC_SERVER_HOST: &str = "karamon.fr";
pub const SERVER_HOST: &str = "play.karamon.fr";
pub const SERVER_PORT: u16 = 25565;
pub const JAVA_MAJOR: u32 = 21;
pub const CLIENT_DISABLED_JAR_REASON: &str = "Java 21";
pub const DEFAULT_MEMORY_MB: u32 = 12288;
pub const SKIN_MAX_BYTES_ACCEPTED_BY_KARAMON_MOD: usize = 32 * 1024;

pub fn server_address(host: &str, port: u16) -> String {
    if port == SERVER_PORT {
        host.to_owned()
    } else {
        format!("{host}:{port}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INTERFACE_IDENTITY: &str = include_str!("../../../../src/shared/Karamon.ts");

    #[test]
    fn the_identity_is_the_one_the_interface_shows() {
        for line in [
            format!("const WEBSITE_URL = '{WEBSITE_URL}';"),
            format!("'{DISCORD_URL}'"),
            "reportsUrl: `${WEBSITE_URL}/panel/api/launcher/reports`".to_owned(),
            "shopApiUrl: `${WEBSITE_URL}/api/shop`".to_owned(),
            "wikiUrl: `${WEBSITE_URL}/wiki`".to_owned(),
            format!("websiteHost: '{WEBSITE_HOST}'"),
            format!("const SERVER_PORT = {SERVER_PORT};"),
            format!("const JAVA_MAJOR = {JAVA_MAJOR};"),
            format!("launcherName: '{LAUNCHER_NAME}'"),
            format!("profileName: '{PROFILE_NAME}'"),
            format!("publicServerHost: '{PUBLIC_SERVER_HOST}'"),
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

    #[test]
    fn the_default_port_is_left_out_of_the_address() {
        assert_eq!(server_address("play.karamon.fr", 25565), "play.karamon.fr");
        assert_eq!(server_address("127.0.0.1", 25566), "127.0.0.1:25566");
    }
}
