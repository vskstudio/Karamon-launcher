use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum GameClient {
    #[default]
    Java,
    Horizon,
}

impl GameClient {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Java => "Java",
            Self::Horizon => "Horizon",
        }
    }
}
