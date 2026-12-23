import { activeClient } from '../state/gameClient';
import { followForever } from '../util/reactive.svelte';

const LAST_THEME = 'karamon:theme';
const root = document.documentElement;

export function restoreTheme(): void {
  root.dataset.theme = localStorage.getItem(LAST_THEME) ?? 'java';
}

export function followClient(): void {
  let started = false;
  followForever(() => {
    const client = activeClient.value;
    localStorage.setItem(LAST_THEME, client);
    const apply = () => {
      root.dataset.theme = client;
    };
    const fades = started && 'startViewTransition' in document && !matchMedia('(prefers-reduced-motion: reduce)').matches;
    started = true;
    if (root.dataset.theme === client) return;
    if (fades) document.startViewTransition(apply).ready.catch(() => undefined);
    else apply();
  });
}
