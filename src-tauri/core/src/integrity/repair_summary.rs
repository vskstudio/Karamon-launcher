pub(crate) fn repair_summary(damaged_pack_files: usize, repaired_configs: usize) -> String {
    let parts: Vec<String> = [
        match damaged_pack_files {
            0 => None,
            1 => Some("1 fichier du pack abîmé a été réinstallé".to_owned()),
            count => Some(format!(
                "{count} fichiers du pack abîmés ont été réinstallés"
            )),
        },
        match repaired_configs {
            0 => None,
            1 => Some("1 fichier de configuration abîmé a été réparé".to_owned()),
            count => Some(format!(
                "{count} fichiers de configuration abîmés ont été réparés"
            )),
        },
    ]
    .into_iter()
    .flatten()
    .collect();
    if parts.is_empty() {
        return "Aucun fichier abîmé trouvé : l'installation est saine.".to_owned();
    }
    format!("{}.", parts.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_summary_counts_what_was_fixed() {
        assert_eq!(
            repair_summary(0, 0),
            "Aucun fichier abîmé trouvé : l'installation est saine."
        );
        assert_eq!(
            repair_summary(1, 2),
            "1 fichier du pack abîmé a été réinstallé, 2 fichiers de configuration abîmés ont été réparés."
        );
    }
}
