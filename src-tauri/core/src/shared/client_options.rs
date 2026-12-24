use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ClientOptions {
    pub(crate) resource_packs: Vec<String>,
    pub(crate) shader_pack: String,
    pub(crate) enable_shaders: bool,
    pub(crate) shader_revision: u64,
}

impl ClientOptions {
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let raw: Map<String, Value> = serde_json::from_str(text).ok()?;
        let resource_packs = raw
            .get("resourcePacks")?
            .as_array()?
            .iter()
            .map(non_empty)
            .collect::<Option<Vec<_>>>()?;
        Some(Self {
            resource_packs,
            shader_pack: raw.get("shaderPack").and_then(non_empty)?,
            enable_shaders: raw.get("enableShaders") != Some(&Value::Bool(false)),
            shader_revision: raw
                .get("shaderRevision")
                .and_then(Value::as_u64)
                .unwrap_or(0),
        })
    }
}

fn non_empty(value: &Value) -> Option<String> {
    value
        .as_str()
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_fields_take_their_defaults() {
        assert_eq!(
            ClientOptions::parse(r#"{"resourcePacks":["vanilla"],"shaderPack":"S"}"#),
            Some(ClientOptions {
                resource_packs: vec!["vanilla".to_owned()],
                shader_pack: "S".to_owned(),
                enable_shaders: true,
                shader_revision: 0,
            })
        );
    }

    #[test]
    fn an_unusable_document_is_refused() {
        for text in [
            "",
            "[]",
            r#"{"shaderPack":"S"}"#,
            r#"{"resourcePacks":[""],"shaderPack":"S"}"#,
            r#"{"resourcePacks":[1],"shaderPack":"S"}"#,
            r#"{"resourcePacks":[],"shaderPack":""}"#,
        ] {
            assert_eq!(ClientOptions::parse(text), None, "{text}");
        }
    }
}
