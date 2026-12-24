use super::mod_toggles::{ToggleReason, ToggledMod, toggled_mod_for};
use crate::shared::pattern::Pattern;

static SODIUM_MODS: [ToggledMod; 5] = [
    ToggledMod {
        id: "sodium",
        label: "Sodium",
        file: Pattern::new("(?i)^sodium-fabric-"),
    },
    ToggledMod {
        id: "iris",
        label: "Iris",
        file: Pattern::new("(?i)^iris-"),
    },
    ToggledMod {
        id: "voxy",
        label: "Voxy",
        file: Pattern::new(r"(?i)^voxy-\d"),
    },
    ToggledMod {
        id: "sodium-extra",
        label: "Sodium Extra",
        file: Pattern::new("(?i)^sodium-extra-"),
    },
    ToggledMod {
        id: "reeses-sodium-options",
        label: "Reese's Sodium Options",
        file: Pattern::new("(?i)^reeses-sodium-options-"),
    },
];

pub(crate) static SODIUM_REASON: ToggleReason = ToggleReason {
    key: "sodium",
    mods: &SODIUM_MODS,
    owns: &SODIUM_MODS,
};

pub(crate) fn sodium_summary(disabled: bool, jars: &[String]) -> String {
    let head = if disabled {
        "Sodium désactivé"
    } else {
        "Sodium réactivé"
    };
    if jars.is_empty() {
        return format!("{head}.");
    }
    let names: Vec<&str> = jars
        .iter()
        .map(|jar| toggled_mod_for(&SODIUM_MODS, jar).map_or(jar.as_str(), |toggled| toggled.label))
        .collect();
    format!("{head} : {}.", names.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_summary_names_the_mods_by_their_label() {
        assert_eq!(
            sodium_summary(
                true,
                &["sodium-fabric-0.6.jar".to_owned(), "autre.jar".to_owned()]
            ),
            "Sodium désactivé : Sodium, autre.jar."
        );
        assert_eq!(sodium_summary(false, &[]), "Sodium réactivé.");
    }
}
