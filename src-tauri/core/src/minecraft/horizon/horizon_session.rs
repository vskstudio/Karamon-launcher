use std::fmt;

use serde_json::json;

use super::super::game_launcher::dashed_uuid;
use crate::auth::ActiveSession;

#[derive(Clone)]
pub(crate) struct HorizonSession {
    pub(crate) name: String,
    pub(crate) uuid: String,
    pub(crate) access_token: String,
}

impl HorizonSession {
    pub(super) fn of(session: &ActiveSession) -> Self {
        Self {
            name: session.profile.name.clone(),
            uuid: dashed_uuid(&session.profile.id),
            access_token: session.access_token.clone(),
        }
    }

    pub(crate) fn to_json(&self) -> String {
        json!({
            "name": self.name,
            "uuid": self.uuid,
            "access_token": self.access_token,
            "user_type": "msa",
        })
        .to_string()
    }
}

impl fmt::Debug for HorizonSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HorizonSession")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}
