use std::net::{Ipv4Addr, Ipv6Addr};

use regex::{Regex, RegexBuilder, escape};

use crate::shared::pattern::{Pattern, replace_where};

const LOCAL: &str = "<local>";
const MIN_FREE_WORD_LENGTH: usize = 3;
const GENERIC_NAMES: [&str; 19] = [
    "admin",
    "default",
    "desktop",
    "dev",
    "guest",
    "home",
    "java",
    "laptop",
    "linux",
    "localhost",
    "mac",
    "macbook",
    "minecraft",
    "pc",
    "root",
    "server",
    "ubuntu",
    "user",
    "windows",
];
const IDENTITY_KEY: &str = r"(?:user(?:[ ._-]?name)?|utilisateur|nom d'utilisateur|host(?:[ _-]?name)?|computer[ _-]?name|machine)";

static WINDOWS_PATH: Pattern = Pattern::new(r"^[A-Za-z]:\\");
static WINDOWS_USER_DIR: Pattern =
    Pattern::new(r#"(?i)(?-u:\b)([A-Z]:(?:\\{1,2}|/)Users(?:\\{1,2}|/))[^\\/"\r\n]+"#);
static UNIX_USER_DIR: Pattern = Pattern::new(r"/(home|Users)/[^/\s]+");
static ACCESS_TOKEN_ARGUMENT: Pattern =
    Pattern::new(r#"(?is)(--accessToken(?:\s+|=))(?:'.*?'|".*?"|\S+)"#);
static AUTHORIZATION: Pattern =
    Pattern::new(r"(?i)(?-u:\b)(Authorization\s*[:=]\s*)(?:Bearer\s+)?[^\s,;]+");
static BEARER: Pattern = Pattern::new(r"(?i)(?-u:\b)Bearer\s+[^\s,;]+");
static LOGGED_IN_AS: Pattern = Pattern::new(r"(?i)(connecté en tant que |logged in as )\S+");
static CHAT_LINE: Pattern = Pattern::new(r"(\[CHAT\] )[^\r\n]*");
static SECRET_FIELD: Pattern = Pattern::new(
    r#"(?i)(["']?(?:accessToken|access_token|refreshToken|refresh_token|session)["']?\s*[:=]\s*)(?:(")[^\s"',;}\]]+"|(')[^\s"',;}\]]+'|[^\s"',;}\]]+)"#,
);
static IPV4: Pattern = Pattern::new(r"(?-u:\b)(?:[0-9]{1,3}\.){3}[0-9]{1,3}(?-u:\b)");
static BRACKETED_IPV6: Pattern = Pattern::new(r"\[([0-9A-Fa-f:]+)\]");
static BARE_IPV6: Pattern = Pattern::new(r"[0-9A-Fa-f:]*:[0-9A-Fa-f:]+");

type Surroundings = fn(before: &str, after: &str) -> bool;

#[derive(Debug)]
struct Mask {
    pattern: Regex,
    allowed: Surroundings,
}

#[derive(Debug)]
pub(super) struct Redactor {
    home: Option<Regex>,
    names: Vec<Mask>,
}

impl Redactor {
    pub(super) fn new(home_dir: &str, local_names: &[String]) -> Self {
        let home = Some(home_dir)
            .filter(|dir| !dir.is_empty())
            .and_then(|dir| literal("", dir, WINDOWS_PATH.is_match(dir)));
        Self {
            home,
            names: local_names
                .iter()
                .map(|name| name.trim())
                .filter(|name| !name.is_empty())
                .flat_map(masks_of)
                .collect(),
        }
    }

    pub(super) fn redact(&self, text: &str) -> String {
        let mut masked = self.home.as_ref().map_or_else(
            || text.to_owned(),
            |home| home.replace_all(text, "<user>").into_owned(),
        );
        for mask in &self.names {
            masked = replace_where(&mask.pattern, &masked, mask.allowed, |_, key| {
                format!("{key}{LOCAL}")
            });
        }
        for (pattern, replacement) in [
            (&WINDOWS_USER_DIR, "${1}<user>"),
            (&UNIX_USER_DIR, "/${1}/<user>"),
            (&ACCESS_TOKEN_ARGUMENT, "${1}[masqué]"),
            (&AUTHORIZATION, "${1}[masqué]"),
            (&BEARER, "Bearer [masqué]"),
            (&LOGGED_IN_AS, "${1}[masqué]"),
            (&CHAT_LINE, "${1}[masqué]"),
            (&SECRET_FIELD, "${1}${2}${3}[masqué]${2}${3}"),
        ] {
            masked = pattern.replace_all(&masked, replacement);
        }
        mask_addresses(&masked)
    }
}

fn literal(before: &str, name: &str, ignore_case: bool) -> Option<Regex> {
    RegexBuilder::new(&format!("{before}{}", escape(name)))
        .case_insensitive(ignore_case)
        .build()
        .ok()
}

fn masks_of(name: &str) -> Vec<Mask> {
    let generic = GENERIC_NAMES.contains(&name.to_lowercase().as_str());
    let separator = if generic {
        r"\s*[:=]\s*"
    } else {
        r"(?:\s*[:=]\s*|\s+)"
    };
    let key = format!(r#"({IDENTITY_KEY}["']?{separator}["']?)"#);
    let mut masks: Vec<(String, Surroundings)> = vec![(key, after_an_identity_key)];
    if !generic {
        masks.push((String::new(), whole_folder));
        if name.encode_utf16().count() >= MIN_FREE_WORD_LENGTH {
            masks.push((String::new(), free_word));
        }
    }
    masks
        .into_iter()
        .filter_map(|(before, allowed)| {
            Some(Mask {
                pattern: literal(&before, name, true)?,
                allowed,
            })
        })
        .collect()
}

fn after_an_identity_key(before: &str, after: &str) -> bool {
    !before.ends_with(is_word) && !after.starts_with(is_word)
}

fn whole_folder(before: &str, after: &str) -> bool {
    let closing =
        |symbol: char| symbol.is_whitespace() || matches!(symbol, '/' | '\\' | '"' | '\'');
    before.ends_with(['/', '\\']) && (after.is_empty() || after.starts_with(closing))
}

fn free_word(before: &str, after: &str) -> bool {
    let in_a_path = |symbol: char| is_word(symbol) || matches!(symbol, '/' | '\\');
    let continues = after
        .strip_prefix('.')
        .is_some_and(|rest| rest.starts_with(is_word));
    !before.ends_with(|symbol| in_a_path(symbol) || symbol == '.')
        && !after.starts_with(in_a_path)
        && !continues
}

fn outside_a_word_or_a_version(before: &str, after: &str) -> bool {
    let joined = |symbol: char| is_word(symbol) || symbol == '.';
    !before.ends_with(joined) && !after.starts_with(joined)
}

fn is_word(symbol: char) -> bool {
    symbol.is_ascii_alphanumeric() || symbol == '_'
}

fn mask_addresses(text: &str) -> String {
    let v4 = |found: &str| {
        if found.parse::<Ipv4Addr>().is_ok() {
            "<ip>".to_owned()
        } else {
            found.to_owned()
        }
    };
    let v6 = |found: &str| {
        if found.parse::<Ipv6Addr>().is_ok() {
            "<ip>".to_owned()
        } else {
            found.to_owned()
        }
    };
    let masked = IPV4.replace_where(text, |_, _| true, |found, _| v4(found));
    let masked = BRACKETED_IPV6.replace_where(
        &masked,
        |_, _| true,
        |_, address| format!("[{}]", v6(address)),
    );
    BARE_IPV6.replace_where(&masked, outside_a_word_or_a_version, |found, _| v6(found))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn redacted(text: &str) -> String {
        Redactor::new("", &[]).redact(text)
    }

    fn with_home(text: &str, home: &str) -> String {
        Redactor::new(home, &[]).redact(text)
    }

    fn with_names(text: &str, names: &[&str]) -> String {
        let names: Vec<String> = names.iter().map(|&name| name.to_owned()).collect();
        Redactor::new("", &names).redact(text)
    }

    #[test]
    fn personal_folders_are_masked_on_every_system() {
        assert_eq!(
            redacted("C:\\Users\\Alice\\AppData\n/Users/bob/Library\n/home/charlie/.minecraft"),
            "C:\\Users\\<user>\\AppData\n/Users/<user>/Library\n/home/<user>/.minecraft"
        );
        assert_eq!(
            redacted(r#"{"dir":"C:\\Users\\Alice\\AppData"} C:/Users/Bob/.minecraft"#),
            r#"{"dir":"C:\\Users\\<user>\\AppData"} C:/Users/<user>/.minecraft"#
        );
        assert_eq!(
            with_home("/Users/Jean Dupont/Library/Karamon", "/Users/Jean Dupont"),
            "<user>/Library/Karamon"
        );
        assert_eq!(
            with_home("c:\\jeux\\alice\\logs", "C:\\Jeux\\Alice"),
            "<user>\\logs"
        );
    }

    #[test]
    fn tokens_are_masked_in_every_form() {
        for (text, expected) in [
            (
                r#""accessToken": "abc.DEF-1""#,
                r#""accessToken": "[masqué]""#,
            ),
            ("refreshToken=refresh-value", "refreshToken=[masqué]"),
            ("session: 'value'", "session: '[masqué]'"),
            (
                "--accessToken abc --uuid 1",
                "--accessToken [masqué] --uuid 1",
            ),
            ("--accessToken 'a b' c", "--accessToken [masqué] c"),
            ("Authorization: Bearer abc", "Authorization: [masqué]"),
            ("Bearer abc", "Bearer [masqué]"),
        ] {
            assert_eq!(redacted(text), expected);
        }
    }

    #[test]
    fn addresses_are_masked_but_not_versions_or_hours() {
        assert_eq!(
            redacted(
                "a=192.168.1.42 b=2001:db8:85a3::8a2e:370:7334 c=[::1] mc=1.21.1 [15:43:06] 999.1.1.1"
            ),
            "a=<ip> b=<ip> c=[<ip>] mc=1.21.1 [15:43:06] 999.1.1.1"
        );
    }

    #[test]
    fn chat_and_discord_names_are_masked() {
        assert_eq!(
            redacted("[Discord] connecté en tant que joueur\n[CHAT] <Joueur> mon code\nsuite"),
            "[Discord] connecté en tant que [masqué]\n[CHAT] [masqué]\nsuite"
        );
    }

    #[test]
    fn machine_names_are_masked_as_words_and_not_inside_packages() {
        assert_eq!(
            with_names(
                "at dev.karamon.Foo.run(Foo.java:3)\nkaramon.jar chargé\nuser karamon, Bonjour karamon.",
                &["karamon"]
            ),
            "at dev.karamon.Foo.run(Foo.java:3)\nkaramon.jar chargé\nuser <local>, Bonjour <local>."
        );
        let generic = "connexion à localhost:25565\nle root du dossier /srv/root/game sur desktop";
        assert_eq!(
            with_names(generic, &["Localhost", "desktop", "root"]),
            generic
        );
    }

    #[test]
    fn a_generic_name_is_masked_only_as_the_value_of_an_identity_key() {
        assert_eq!(
            with_names(
                "user.name=admin\nHostname: desktop, user=root\n\"user\": \"guest\"",
                &["admin", "desktop", "root", "guest"]
            ),
            "user.name=<local>\nHostname: <local>, user=<local>\n\"user\": \"<local>\""
        );
        let sentence = "user home directory\nhost server started";
        assert_eq!(with_names(sentence, &["home", "server"]), sentence);
    }

    #[test]
    fn a_short_name_is_masked_only_where_it_is_certain() {
        assert_eq!(
            with_names(
                "user al\nUSERNAME=al\n/srv/al/game et C:\\Jeux\\al\\logs\nal dente, alpha, val",
                &["al"]
            ),
            "user <local>\nUSERNAME=<local>\n/srv/<local>/game et C:\\Jeux\\<local>\\logs\nal dente, alpha, val"
        );
    }
}
