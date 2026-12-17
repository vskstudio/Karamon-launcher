export const GRAPHICS_PRESETS = ['light', 'balanced', 'full'] as const;

export type GraphicsPreset = (typeof GRAPHICS_PRESETS)[number];

export type LoweredGraphicsPreset = Exclude<GraphicsPreset, 'full'>;

export const GRAPHICS_PRESET_LABELS: Readonly<Record<GraphicsPreset, string>> = {
  light: 'Léger',
  balanced: 'Équilibré',
  full: 'Beau',
};

export function isGraphicsPreset(value: unknown): value is GraphicsPreset {
  return typeof value === 'string' && (GRAPHICS_PRESETS as readonly string[]).includes(value);
}

export function isLoweredGraphicsPreset(preset: GraphicsPreset): preset is LoweredGraphicsPreset {
  return preset !== 'full';
}

export function firstRunGraphicsPreset(lowEndReasons: readonly string[]): GraphicsPreset {
  return lowEndReasons.length > 0 ? 'light' : 'balanced';
}
