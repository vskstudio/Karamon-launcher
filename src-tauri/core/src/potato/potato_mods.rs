use crate::modtoggles::mod_toggles::{ToggleReason, ToggledMod};
use crate::shared::graphics_preset::LoweredPreset;
use crate::shared::pattern::Pattern;

pub(crate) const GRAPHICS_REASON_KEY: &str = "graphics";

pub(crate) static POTATO_MODS: [ToggledMod; 3] = [
    voxy(),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modtoggles::mod_toggles::toggled_mod_for;

    #[test]
    fn particular_is_left_alone_and_particle_rain_is_parked() {
        assert!(toggled_mod_for(&POTATO_MODS, "particular-1.21.1-Fabric-1.5.5.jar").is_none());
        assert_eq!(
            toggled_mod_for(&POTATO_MODS, "particlerain-4.0.0-beta.10+1.21.1-fabric.jar")
                .map(|toggled| toggled.id),
            Some("particlerain")
        );
    }
}
