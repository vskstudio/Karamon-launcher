import type { Snippet } from 'svelte';
import type { PixelIconName } from './pixelIcons';

export interface SelectItem<T extends string> {
  value: T;
  label: string;
}

export interface SegmentedItem<T extends string> extends SelectItem<T> {
  pixel?: PixelIconName;
  badge?: Snippet;
  controls?: string;
}
