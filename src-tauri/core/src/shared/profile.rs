use serde_json::{Map, Value};

use super::client_options::ClientOptions;
use super::fabric_version::FabricVersion;

const EMBEDDED_PACK: &str = include_str!("../../../../content/pack.json");
const EMBEDDED_CLIENT_OPTIONS: &str = include_str!("../../../../content/client-options.json");
const DEFAULT_MINECRAFT: &str = "1.21.1";
const DEFAULT_CDN: &str = "https://karamon.fr/downloads/";
const DEFAULT_DISABLED_JAR_PREFIX: &str = "c2me-fabric";
const PROTOCOL_VERSION: u32 = 767;

/// The pack this launcher installs: its versions and where it is published.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KaramonProfile {
    /// The version of the pack.
    pub version: String,
    /// The version of Minecraft.
    pub minecraft: String,
    /// The number of the network protocol of that Minecraft version.
    pub protocol_version: u32,
    /// The version of the Fabric loader, used when the installed pack gives none.
    pub fabric_version: FabricVersion,
    /// The address of the folder the pack is published in.
    pub cdn_base_url: String,
    pub(crate) client_disabled_jar_prefixes: Vec<String>,
    pub(crate) client_options: Option<ClientOptions>,
}

impl KaramonProfile {
    /// The pack this launcher was built with.
    pub fn embedded() -> Self {
        Self::parse(EMBEDDED_PACK, ClientOptions::parse(EMBEDDED_CLIENT_OPTIONS))
    }

    pub(crate) fn parse(pack_json: &str, client_options: Option<ClientOptions>) -> Self {
        let pack: Map<String, Value> = serde_json::from_str(pack_json).unwrap_or_default();
        let text = |key: &str, fallback: &str| {
            pack.get(key)
                .and_then(Value::as_str)
                .filter(|value| !value.is_empty())
                .unwrap_or(fallback)
                .to_owned()
        };
        let prefixes: Vec<String> = pack
            .get("clientDisabledJarPrefixes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|prefix| !prefix.is_empty())
            .map(str::to_owned)
            .collect();
        Self {
            version: text("version", "inconnu"),
            minecraft: text("minecraft", DEFAULT_MINECRAFT),
            protocol_version: PROTOCOL_VERSION,
            fabric_version: FabricVersion::parse(&text("loaderVersion", "")).unwrap_or_default(),
            cdn_base_url: text("cdnBaseUrl", DEFAULT_CDN),
            client_disabled_jar_prefixes: if prefixes.is_empty() {
                vec![DEFAULT_DISABLED_JAR_PREFIX.to_owned()]
            } else {
                prefixes
            },
            client_options,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_embedded_pack_is_usable() {
        let profile = KaramonProfile::embedded();
        assert!(
            profile
                .version
                .starts_with(|digit: char| digit.is_ascii_digit())
        );
        assert!(profile.cdn_base_url.starts_with("https://"));
        assert!(profile.client_options.is_some());
    }

    #[test]
    fn an_empty_pack_takes_every_default() {
        let profile =
            KaramonProfile::parse(r#"{"minecraft":"","clientDisabledJarPrefixes":[""]}"#, None);
        assert_eq!(profile.minecraft, DEFAULT_MINECRAFT);
        assert_eq!(profile.version, "inconnu");
        assert_eq!(
            profile.client_disabled_jar_prefixes,
            [DEFAULT_DISABLED_JAR_PREFIX]
        );
    }
}
