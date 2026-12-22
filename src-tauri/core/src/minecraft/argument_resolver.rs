use super::rule_evaluator::RuleContext;
use super::version_resolver::{GameVersion, OneOrMany, RawArgument};

pub(super) const CLASSPATH_SEPARATOR: &str = if cfg!(windows) { ";" } else { ":" };
const DEFAULT_JVM: [&str; 6] = [
    "-Djava.library.path=${natives_directory}",
    "-Djna.tmpdir=${natives_directory}",
    "-Dorg.lwjgl.system.SharedLibraryExtractPath=${natives_directory}",
    "-Dio.netty.native.workdir=${natives_directory}",
    "-cp",
    "${classpath}",
];
const LEGACY_JVM: [&str; 3] = [
    "-Djava.library.path=${natives_directory}",
    "-cp",
    "${classpath}",
];

#[derive(Debug, Clone, Default)]
pub(super) struct ArgumentVars {
    pub(super) player_name: String,
    pub(super) player_uuid: String,
    pub(super) access_token: String,
    pub(super) user_type: String,
    pub(super) version_name: String,
    pub(super) version_type: String,
    pub(super) game_dir: String,
    pub(super) assets_root: String,
    pub(super) assets_index: String,
    pub(super) classpath: String,
    pub(super) natives_dir: String,
    pub(super) launcher_name: String,
    pub(super) launcher_version: String,
}

impl ArgumentVars {
    fn value(&self, name: &str) -> &str {
        match name {
            "auth_player_name" => &self.player_name,
            "auth_uuid" => &self.player_uuid,
            "auth_access_token" | "auth_session" => &self.access_token,
            "user_type" => &self.user_type,
            "user_properties" => "{}",
            "version_name" => &self.version_name,
            "version_type" => &self.version_type,
            "game_directory" => &self.game_dir,
            "assets_root" | "game_assets" | "library_directory" => &self.assets_root,
            "assets_index_name" => &self.assets_index,
            "classpath" => &self.classpath,
            "natives_directory" => &self.natives_dir,
            "launcher_name" => &self.launcher_name,
            "launcher_version" => &self.launcher_version,
            "classpath_separator" => CLASSPATH_SEPARATOR,
            "resolution_width" => "1280",
            "resolution_height" => "720",
            _ => "",
        }
    }

    fn fill(&self, argument: &str) -> String {
        let mut filled = String::with_capacity(argument.len());
        let mut rest = argument;
        while let Some((before, after)) = rest.split_once("${") {
            filled.push_str(before);
            if let Some((name, next)) = after.split_once('}').filter(|(name, _)| is_variable(name))
            {
                filled.push_str(self.value(name));
                rest = next;
            } else {
                filled.push_str("${");
                rest = after;
            }
        }
        filled.push_str(rest);
        filled
    }
}

fn is_variable(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|letter| letter.is_ascii_alphabetic() || letter == b'_')
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ResolvedArguments {
    pub(super) jvm: Vec<String>,
    pub(super) game: Vec<String>,
}

pub(super) fn resolve(version: &GameVersion, vars: &ArgumentVars) -> ResolvedArguments {
    let fill_all = |arguments: &[&str]| {
        arguments
            .iter()
            .map(|argument| vars.fill(argument))
            .collect()
    };
    if let Some(legacy) = &version.minecraft_arguments {
        return ResolvedArguments {
            jvm: fill_all(&LEGACY_JVM),
            game: fill_all(&legacy.split_whitespace().collect::<Vec<_>>()),
        };
    }
    let context = RuleContext::current();
    let jvm = if version.arguments.jvm.is_empty() {
        fill_all(&DEFAULT_JVM)
    } else {
        fill_all(&kept(&version.arguments.jvm, &context))
    };
    ResolvedArguments {
        jvm,
        game: fill_all(&kept(&version.arguments.game, &context)),
    }
}

fn kept<'version>(arguments: &'version [RawArgument], context: &RuleContext) -> Vec<&'version str> {
    let mut kept = Vec::new();
    for argument in arguments {
        match argument {
            RawArgument::Plain(text) => kept.push(text.as_str()),
            RawArgument::Ruled { rules, value } if context.allows(rules) => match value {
                OneOrMany::One(text) => kept.push(text),
                OneOrMany::Many(texts) => kept.extend(texts.iter().map(String::as_str)),
            },
            RawArgument::Ruled { .. } => {}
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars() -> ArgumentVars {
        ArgumentVars {
            player_name: "Dresseur".to_owned(),
            assets_root: "/a".to_owned(),
            classpath: "x:y".to_owned(),
            natives_dir: "/n".to_owned(),
            ..ArgumentVars::default()
        }
    }

    #[test]
    fn variables_are_filled_and_the_unknown_ones_are_empty() {
        let filled = [
            "${auth_player_name}/${assets_root}",
            "${inconnu}.",
            "${",
            "${a b}",
            "$x",
        ]
        .map(|text| vars().fill(text));
        assert_eq!(filled, ["Dresseur//a", ".", "${", "${a b}", "$x"]);
    }

    #[test]
    fn arguments_follow_their_rules() {
        let version = GameVersion {
            arguments: serde_json::from_str(
                r#"{"game":["--username","${auth_player_name}",
                    {"rules":[{"action":"allow","features":{"is_demo_user":true}}],"value":"--demo"},
                    {"rules":[{"action":"allow"}],"value":["--x","1"]}],
                   "jvm":["-cp","${classpath}"]}"#,
            )
            .unwrap(),
            ..GameVersion::default()
        };
        let resolved = resolve(&version, &vars());
        assert_eq!(resolved.game, ["--username", "Dresseur", "--x", "1"]);
        assert_eq!(resolved.jvm, ["-cp", "x:y"]);
    }

    #[test]
    fn an_old_version_gets_the_old_arguments() {
        let version = GameVersion {
            minecraft_arguments: Some("--username  ${auth_player_name}".to_owned()),
            ..GameVersion::default()
        };
        let resolved = resolve(&version, &vars());
        assert_eq!(resolved.game, ["--username", "Dresseur"]);
        assert_eq!(resolved.jvm, ["-Djava.library.path=/n", "-cp", "x:y"]);
    }
}
