use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GraphicsPreset {
    Light,
    Balanced,
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LoweredPreset {
    Light,
    Balanced,
}

impl GraphicsPreset {
    pub fn label(self) -> &'static str {
        match self {
            Self::Light => "Léger",
            Self::Balanced => "Équilibré",
            Self::Full => "Beau",
        }
    }

    pub fn lowered(self) -> Option<LoweredPreset> {
        match self {
            Self::Light => Some(LoweredPreset::Light),
            Self::Balanced => Some(LoweredPreset::Balanced),
            Self::Full => None,
        }
    }

    pub fn for_first_run(low_end_reasons: &[String]) -> Self {
        if low_end_reasons.is_empty() {
            Self::Balanced
        } else {
            Self::Light
        }
    }
}
