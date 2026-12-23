use std::collections::HashSet;

use crate::config::AppConfig;
use crate::modtoggles::mod_toggles::{ActiveReason, ModToggles};
use crate::modtoggles::sodium_off::{SODIUM_REASON, sodium_summary};
use crate::potato::potato_mode::{apply_settings, potato_summary, restore_settings};
use crate::potato::potato_mods::{GRAPHICS_REASON_KEY, graphics_reason};
use crate::shared::feedback::Feedback;
use crate::shared::game_instance::GameInstance;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ToggleTrigger {
    Sync,
    Graphics,
    Sodium,
}

impl ToggleTrigger {
    pub(super) fn changed(before: &AppConfig, after: &AppConfig) -> Vec<Self> {
        let graphics = (after.graphics_preset != before.graphics_preset).then_some(Self::Graphics);
        let sodium = (after.disable_sodium != before.disable_sodium).then_some(Self::Sodium);
        graphics.into_iter().chain(sodium).collect()
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Sync => "Synchronisation",
            Self::Graphics => "Préréglage graphique",
            Self::Sodium => "Désactiver Sodium",
        }
    }
}

pub(super) fn reconcile_player_toggles(
    instance: &GameInstance,
    config: &AppConfig,
    pack_jars: Option<&HashSet<String>>,
    trigger: ToggleTrigger,
    feedback: Feedback<'_>,
) {
    let preset = config.graphics_preset;
    let lowered = preset.lowered();
    let graphics = ActiveReason {
        reason: graphics_reason(lowered),
        active: lowered.is_some(),
    };
    let sodium = ActiveReason {
        reason: SODIUM_REASON,
        active: config.disable_sodium,
    };
    let sodium_key = sodium.reason.key;
    let order = if trigger == ToggleTrigger::Sodium {
        [sodium, graphics]
    } else {
        [graphics, sodium]
    };
    let mut changes = ModToggles::new(instance).reconcile(&order, pack_jars);
    let graphics_mods = changes.remove(GRAPHICS_REASON_KEY).unwrap_or_default();
    let sodium_mods = changes.remove(sodium_key).unwrap_or_default();

    let applied = lowered.map_or_else(
        || restore_settings(instance),
        |quality| apply_settings(instance, quality),
    );
    let files_moved = [
        &applied.settings,
        &applied.restored,
        &graphics_mods.parked,
        &graphics_mods.unparked,
    ]
    .iter()
    .any(|list| !list.is_empty());
    if files_moved
        || trigger == ToggleTrigger::Graphics
        || (trigger == ToggleTrigger::Sync && lowered.is_some())
    {
        feedback.status(potato_summary(
            preset,
            &applied,
            &graphics_mods.parked,
            &graphics_mods.unparked,
        ));
    }
    for error in applied.errors.iter().chain(&graphics_mods.errors) {
        feedback.status(format!("Graphismes, fichier ignoré : {error}"));
    }

    let moved = if config.disable_sodium {
        &sodium_mods.parked
    } else {
        &sodium_mods.unparked
    };
    if trigger == ToggleTrigger::Sodium || !moved.is_empty() {
        feedback.status(sodium_summary(config.disable_sodium, moved));
    }
    for error in &sodium_mods.errors {
        feedback.status(format!("Désactiver Sodium, fichier ignoré : {error}"));
    }
}
