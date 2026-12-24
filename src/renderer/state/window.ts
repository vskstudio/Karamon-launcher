import { signal } from '../util/reactive.svelte';
import { api } from './api';

export const windowVisible = signal(true);

export function wireWindowEvents(): void {
  api.onWindowVisible((visible) => {
    windowVisible.value = visible;
  });
}
