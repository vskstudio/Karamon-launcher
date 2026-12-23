use crate::modtoggles::mod_toggles::{ToggleReason, ToggledMod};
use crate::shared::graphics_preset::LoweredPreset;
use crate::shared::pattern::Pattern;

pub(crate) const GRAPHICS_REASON_KEY: &str = "graphics";

pub(crate) static POTATO_MODS: [ToggledMod; 4] = [
    voxy(),
    ToggledMod {
        id: "particular",
        label: "Particular (particules d’ambiance)",
        file: Pattern::new("(?i)^particular-"),
    },
    ToggledMod {
        id: "particlerain",
        label: "Particle Rain (particules météo)",
        file: Pattern::new("(?i)^particlerain-"),
    },
    ToggledMod {
        id: "sound_physics_remastered",
        label: "Sound Physics Remastered (sons réalistes)",
        file: Pattern::new("(?i)^sound-physics-remastered-"),
    },
];

static BALANCED_MODS: [ToggledMod; 1] = [voxy()];

const fn voxy() -> ToggledMod {
    ToggledMod {
        id: "voxy",
        label: "Voxy (vue lointaine)",
        file: Pattern::new(r"(?i)^voxy-\d"),
    }
}

pub(crate) fn graphics_reason(preset: Option<LoweredPreset>) -> ToggleReason {
    ToggleReason {
        key: GRAPHICS_REASON_KEY,
        mods: match preset {
            Some(LoweredPreset::Balanced) => &BALANCED_MODS,
            Some(LoweredPreset::Light) | None => &POTATO_MODS,
        },
        owns: &POTATO_MODS,
    }
}
