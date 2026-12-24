use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use karamon_core::auth::offline_skin::SkinModel;
use karamon_core::auth::{AccountKind, MinecraftProfile};
use karamon_core::reports::ConsentAnswer;
use karamon_core::wiki::is_slug;
use serde_json::{Map, Value};
use thiserror::Error;
use url::Url;

const FILE_NAME_MAX: usize = 255;
const ID_MAX: usize = 128;
const URL_MAX: usize = 2048;
const PLAYER_NAME_MAX: usize = 64;
const LOG_EXPORT_MAX: usize = 16 * 1024 * 1024;
const SKIN_BASE64_MAX: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("Demande invalide reçue par le launcher : {0} attendu.")]
pub(crate) struct InvalidRequest(&'static str);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OfflineSkin {
    pub(crate) name: String,
    pub(crate) png: Vec<u8>,
    pub(crate) model: SkinModel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReportAnswer {
    pub(crate) id: String,
    pub(crate) answer: ConsentAnswer,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Request {
    Minimize,
    ToggleMaximize,
    Close,
    GetConfig,
    SaveConfig(Map<String, Value>),
    SetupMinecraft,
    Play,
    PlayJava,
    HorizonState,
    RepairHorizon,
    UninstallHorizon,
    SyncMods,
    Repair,
    PingServer,
    OpenInstance,
    ExportLogs(String),
    ListMods,
    SystemInfo,
    ListJava,
    OpenExternal(String),
    ListCrashes,
    ReadCrash(String),
    DeleteCrash(String),
    CopyCrash(String),
    RevealCrash(String),
    PackInfo,
    SkinUrl(MinecraftProfile),
    SaveOfflineSkin(OfflineSkin),
    ResetOfflineSkin(String),
    Login,
    LoginOffline(String),
    CheckName(String),
    SwitchAccount(String),
    Logout,
    GetSession,
    GetStats,
    ResetStats,
    ListScreenshots,
    DeleteScreenshot(String),
    CopyScreenshot(String),
    CreateBackup,
    ListBackups,
    DeleteBackup(String),
    SendManualReport,
    AnswerReportConsent(ReportAnswer),
    ShopCatalog,
    ShopCheckout(String),
    ShopPortal,
    WikiIndex,
    WikiPage(String),
    UpdateInstall,
    UpdateCheck,
}

impl Request {
    pub(crate) fn parse(channel: &str, input: Value) -> Result<Self, InvalidRequest> {
        Ok(match channel {
            "window:minimize" => Self::Minimize,
            "window:maximize" => Self::ToggleMaximize,
            "window:close" => Self::Close,
            "config:get" => Self::GetConfig,
            "config:set" => Self::SaveConfig(record(input, "des réglages")?),
            "minecraft:setup" => Self::SetupMinecraft,
            "launch:play" => Self::Play,
            "launch:play-java" => Self::PlayJava,
            "horizon:state" => Self::HorizonState,
            "horizon:repair" => Self::RepairHorizon,
            "horizon:uninstall" => Self::UninstallHorizon,
            "launch:sync-mods" => Self::SyncMods,
            "launch:repair" => Self::Repair,
            "server:ping" => Self::PingServer,
            "folder:instance" => Self::OpenInstance,
            "logs:export" => Self::ExportLogs(text(input, "le texte du journal", LOG_EXPORT_MAX)?),
            "mods:list" => Self::ListMods,
            "system:info" => Self::SystemInfo,
            "java:list" => Self::ListJava,
            "shell:open-external" => Self::OpenExternal(web_address(input)?),
            "crashes:list" => Self::ListCrashes,
            "crashes:read" => Self::ReadCrash(file_name(input)?),
            "crashes:delete" => Self::DeleteCrash(file_name(input)?),
            "crashes:copy" => Self::CopyCrash(file_name(input)?),
            "crashes:reveal" => Self::RevealCrash(file_name(input)?),
            "pack:info" => Self::PackInfo,
            "skin:url" => Self::SkinUrl(minecraft_profile(input)?),
            "skin:offline-set" => Self::SaveOfflineSkin(offline_skin(input)?),
            "skin:offline-reset" => Self::ResetOfflineSkin(player_name(input)?),
            "auth:login" => Self::Login,
            "auth:login-offline" => Self::LoginOffline(player_name(input)?),
            "auth:check-name" => Self::CheckName(player_name(input)?),
            "auth:switch" => Self::SwitchAccount(identifier(input)?),
            "auth:logout" => Self::Logout,
            "auth:get-session" => Self::GetSession,
            "stats:get" => Self::GetStats,
            "stats:reset" => Self::ResetStats,
            "screenshots:list" => Self::ListScreenshots,
            "screenshots:delete" => Self::DeleteScreenshot(file_name(input)?),
            "screenshots:copy" => Self::CopyScreenshot(file_name(input)?),
            "backup:create" => Self::CreateBackup,
            "backup:list" => Self::ListBackups,
            "backup:delete" => Self::DeleteBackup(file_name(input)?),
            "reports:send-manual" => Self::SendManualReport,
            "reports:consent" => Self::AnswerReportConsent(report_answer(input)?),
            "shop:offers" => Self::ShopCatalog,
            "shop:checkout" => Self::ShopCheckout(identifier(input)?),
            "shop:portal" => Self::ShopPortal,
            "wiki:index" => Self::WikiIndex,
            "wiki:page" => Self::WikiPage(wiki_slug(input)?),
            "update:install" => Self::UpdateInstall,
            "update:check" => Self::UpdateCheck,
            _ => return Err(InvalidRequest("une demande connue")),
        })
    }
}

fn text(input: Value, expected: &'static str, max: usize) -> Result<String, InvalidRequest> {
    if let Value::String(value) = input
        && value.encode_utf16().count() <= max
    {
        return Ok(value);
    }
    Err(InvalidRequest(expected))
}

fn filled_text(input: Value, expected: &'static str, max: usize) -> Result<String, InvalidRequest> {
    text(input, expected, max).and_then(|value| {
        if value.trim().is_empty() {
            Err(InvalidRequest(expected))
        } else {
            Ok(value)
        }
    })
}

fn file_name(input: Value) -> Result<String, InvalidRequest> {
    filled_text(input, "un nom de fichier", FILE_NAME_MAX)
}

fn identifier(input: Value) -> Result<String, InvalidRequest> {
    filled_text(input, "un identifiant", ID_MAX)
}

fn wiki_slug(input: Value) -> Result<String, InvalidRequest> {
    const EXPECTED: &str = "une page du wiki";
    text(input, EXPECTED, ID_MAX).and_then(|slug| {
        if is_slug(&slug) {
            Ok(slug)
        } else {
            Err(InvalidRequest(EXPECTED))
        }
    })
}

fn player_name(input: Value) -> Result<String, InvalidRequest> {
    filled_text(input, "un pseudo", PLAYER_NAME_MAX)
}

fn web_address(input: Value) -> Result<String, InvalidRequest> {
    const EXPECTED: &str = "une adresse web";
    let address = text(input, EXPECTED, URL_MAX)?;
    if is_web_address(&address) && !address.contains(char::is_whitespace) {
        Ok(address)
    } else {
        Err(InvalidRequest(EXPECTED))
    }
}

pub(crate) fn is_web_address(address: &str) -> bool {
    Url::parse(address).is_ok_and(|url| matches!(url.scheme(), "http" | "https"))
}

fn record(input: Value, expected: &'static str) -> Result<Map<String, Value>, InvalidRequest> {
    if let Value::Object(fields) = input {
        return Ok(fields);
    }
    Err(InvalidRequest(expected))
}

fn take(fields: &mut Map<String, Value>, key: &str) -> Value {
    fields.remove(key).unwrap_or_default()
}

fn minecraft_profile(input: Value) -> Result<MinecraftProfile, InvalidRequest> {
    let mut fields = record(input, "un compte Minecraft")?;
    Ok(MinecraftProfile {
        id: identifier(take(&mut fields, "id"))?,
        name: player_name(take(&mut fields, "name"))?,
        kind: match take(&mut fields, "kind").as_str() {
            Some("microsoft") => AccountKind::Microsoft,
            Some("offline") => AccountKind::Offline,
            _ => return Err(InvalidRequest("un type de compte")),
        },
    })
}

fn offline_skin(input: Value) -> Result<OfflineSkin, InvalidRequest> {
    const IMAGE: &str = "une image de skin";
    let mut fields = record(input, "un skin")?;
    let name = player_name(take(&mut fields, "name"))?;
    let encoded = filled_text(take(&mut fields, "png"), IMAGE, SKIN_BASE64_MAX)?;
    Ok(OfflineSkin {
        name,
        png: STANDARD.decode(encoded).or(Err(InvalidRequest(IMAGE)))?,
        model: match take(&mut fields, "model").as_str() {
            Some("classic") => SkinModel::Classic,
            Some("slim") => SkinModel::Slim,
            _ => return Err(InvalidRequest("une largeur de bras")),
        },
    })
}

fn report_answer(input: Value) -> Result<ReportAnswer, InvalidRequest> {
    let mut fields = record(input, "une réponse au rapport")?;
    let id = identifier(take(&mut fields, "reportId"))?;
    let mut ticked = |name| take(&mut fields, name) == Value::Bool(true);
    let answer = match (ticked("send"), ticked("always")) {
        (false, _) => ConsentAnswer::Refuse,
        (true, false) => ConsentAnswer::Send,
        (true, true) => ConsentAnswer::SendAlways,
    };
    Ok(ReportAnswer { id, answer })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const CONTRACT: &str = include_str!("../../src/ipc/contract.ts");

    #[test]
    fn every_channel_of_the_interface_is_known() {
        let channels: Vec<&str> = ["invoke('", "send('"]
            .iter()
            .flat_map(|call| CONTRACT.split(call).skip(1))
            .map(|rest| rest.split_once('\'').unwrap().0)
            .collect();
        assert!(channels.len() > 40);
        for channel in channels {
            let unknown = InvalidRequest("une demande connue");
            assert_ne!(
                Request::parse(channel, Value::Null),
                Err(unknown),
                "{channel}"
            );
        }
        assert_eq!(
            Request::parse("fichier:tout-effacer", Value::Null),
            Err(InvalidRequest("une demande connue"))
        );
    }

    #[test]
    fn names_are_checked_before_they_reach_the_disk() {
        for input in [Value::Null, json!(3), json!("  "), json!("x".repeat(256))] {
            assert_eq!(
                Request::parse("crashes:read", input),
                Err(InvalidRequest("un nom de fichier"))
            );
        }
        assert_eq!(
            Request::parse("crashes:read", json!("crash-1.txt")),
            Ok(Request::ReadCrash("crash-1.txt".to_owned()))
        );
    }

    #[test]
    fn only_web_addresses_are_opened() {
        for address in [
            "file:///etc/passwd",
            "https://a b",
            "javascript:alert(1)",
            "https://",
        ] {
            assert_eq!(
                Request::parse("shell:open-external", json!(address)),
                Err(InvalidRequest("une adresse web")),
                "{address}"
            );
        }
        assert_eq!(
            Request::parse("shell:open-external", json!("HTTPS://karamon.fr/x")),
            Ok(Request::OpenExternal("HTTPS://karamon.fr/x".to_owned()))
        );
    }

    #[test]
    fn a_skin_carries_its_decoded_image() {
        let skin = json!({ "name": "Rayan", "png": "aGk=", "model": "slim" });
        assert_eq!(
            Request::parse("skin:offline-set", skin),
            Ok(Request::SaveOfflineSkin(OfflineSkin {
                name: "Rayan".to_owned(),
                png: b"hi".to_vec(),
                model: SkinModel::Slim,
            }))
        );
        let broken = json!({ "name": "Rayan", "png": "%%%", "model": "slim" });
        assert_eq!(
            Request::parse("skin:offline-set", broken),
            Err(InvalidRequest("une image de skin"))
        );
    }

    #[test]
    fn a_report_is_only_sent_on_a_plain_yes() {
        for (send, always, answer) in [
            (json!("true"), json!(true), ConsentAnswer::Refuse),
            (json!(true), json!("true"), ConsentAnswer::Send),
            (json!(true), json!(true), ConsentAnswer::SendAlways),
        ] {
            let input = json!({ "reportId": "r1", "send": send, "always": always });
            assert_eq!(
                Request::parse("reports:consent", input),
                Ok(Request::AnswerReportConsent(ReportAnswer {
                    id: "r1".to_owned(),
                    answer,
                }))
            );
        }
    }

    #[test]
    fn a_wiki_page_is_named_by_a_plain_slug() {
        assert_eq!(
            Request::parse("wiki:page", json!("mondes")),
            Ok(Request::WikiPage("mondes".to_owned()))
        );
        for slug in ["", "../auth", "Mondes", "a/b"] {
            assert_eq!(
                Request::parse("wiki:page", json!(slug)),
                Err(InvalidRequest("une page du wiki"))
            );
        }
    }

    #[test]
    fn an_account_needs_a_known_kind() {
        let account = |kind: &str| json!({ "id": "1", "name": "Rayan", "kind": kind });
        assert!(matches!(
            Request::parse("skin:url", account("offline")),
            Ok(Request::SkinUrl(MinecraftProfile {
                kind: AccountKind::Offline,
                ..
            }))
        ));
        assert_eq!(
            Request::parse("skin:url", account("autre")),
            Err(InvalidRequest("un type de compte"))
        );
    }
}
