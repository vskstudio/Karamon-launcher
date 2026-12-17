import type { LoweredGraphicsPreset } from '../../../shared/GraphicsPreset.ts';
import type { ToggleReason, ToggledMod } from '../modtoggles/ModToggles.ts';

const VOXY: ToggledMod = { id: 'voxy', label: 'Voxy (vue lointaine)', file: /^voxy-\d/i };

export const POTATO_MODS: ToggledMod[] = [
  VOXY,
  { id: 'particular', label: 'Particular (particules d’ambiance)', file: /^particular-/i },
  { id: 'particlerain', label: 'Particle Rain (particules météo)', file: /^particlerain-/i },
  { id: 'sound_physics_remastered', label: 'Sound Physics Remastered (sons réalistes)', file: /^sound-physics-remastered-/i },
];

const PRESET_MODS: Readonly<Record<LoweredGraphicsPreset, ToggledMod[]>> = {
  light: POTATO_MODS,
  balanced: [VOXY],
};

export const GRAPHICS_REASON_KEY = 'graphics';

export function graphicsReason(preset: LoweredGraphicsPreset | null): ToggleReason {
  return { key: GRAPHICS_REASON_KEY, mods: preset ? PRESET_MODS[preset] : POTATO_MODS, owns: POTATO_MODS };
}
