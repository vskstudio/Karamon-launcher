export const GRAPHICS_PRESETS = ['light', 'balanced', 'full'] as const;

export type GraphicsPreset = (typeof GRAPHICS_PRESETS)[number];

export const GRAPHICS_PRESET_LABELS: Readonly<Record<GraphicsPreset, string>> = {
  light: 'Léger',
  balanced: 'Équilibré',
  full: 'Beau',
};
