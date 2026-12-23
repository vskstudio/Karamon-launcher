const FROZEN_WINDOW_CLOSED: u32 = 0xCFFF_FFFF;
const FORBIDDEN_MEMORY_ACCESS: u32 = 0xC000_0005;
const ABRUPT_STOP: u32 = 0xC000_0409;

pub(crate) const OUT_OF_MEMORY_SUMMARY: &str =
    "Le PC n'avait plus assez de mémoire libre pour Java";

pub(crate) fn exit_label(code: Option<i32>) -> String {
    let Some(code) = code else {
        return "code inconnu".to_owned();
    };
    let windows_code = code.cast_unsigned();
    let label = match windows_code {
        FROZEN_WINDOW_CLOSED => "fenêtre figée, fermée par Windows",
        FORBIDDEN_MEMORY_ACCESS => "accès mémoire interdit",
        ABRUPT_STOP => "arrêt brutal",
        _ => return format!("code {code}"),
    };
    format!("code {windows_code}, {label}")
}

pub(crate) fn exit_advice(code: Option<i32>, crash_summary: &[String]) -> Option<String> {
    if crash_summary
        .iter()
        .any(|line| line == OUT_OF_MEMORY_SUMMARY)
    {
        return Some(format!(
            "{OUT_OF_MEMORY_SUMMARY}. Ferme ton navigateur et les autres jeux, puis baisse la mémoire allouée dans les réglages."
        ));
    }
    (code.map(i32::cast_unsigned) == Some(FROZEN_WINDOW_CLOSED)).then(|| {
        "Windows a fermé Minecraft pendant un chargement. Au prochain lancement, attends sans cliquer dans la fenêtre. Si ça recommence, choisis Graphismes Léger dans les réglages."
            .to_owned()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FROZEN: i32 = -805_306_369;

    #[test]
    fn windows_codes_are_explained_and_the_others_stay_plain() {
        assert_eq!(
            exit_label(Some(FROZEN)),
            "code 3489660927, fenêtre figée, fermée par Windows"
        );
        assert_eq!(
            exit_label(Some(-1_073_740_791)),
            "code 3221226505, arrêt brutal"
        );
        assert_eq!(
            exit_label(Some(-1_073_741_819)),
            "code 3221225477, accès mémoire interdit"
        );
        assert_eq!(exit_label(Some(1)), "code 1");
        assert_eq!(exit_label(None), "code inconnu");
    }

    #[test]
    fn advice_only_comes_with_what_the_player_can_change() {
        let frozen = exit_advice(Some(FROZEN), &[]).unwrap();
        assert!(frozen.contains("Graphismes Léger"));
        let starved = exit_advice(Some(1), &[OUT_OF_MEMORY_SUMMARY.to_owned()]).unwrap();
        assert!(starved.contains("baisse la mémoire allouée"));
        assert_eq!(exit_advice(Some(1), &["Boum".to_owned()]), None);
    }
}
