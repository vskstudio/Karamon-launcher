import { followForever } from '../util/reactive.svelte';
import type { GameClient } from '../../shared/GameClient';
import { activeClient } from '../state/gameClient';

const LAST_THEME = 'karamon:theme';
const SWEEP: KeyframeAnimationOptions = { duration: 1000, easing: 'cubic-bezier(0.45, 0, 0.4, 1)' };

const GLOW_INNER_EDGE = 0.78;

const root = document.documentElement;
const reducedMotion = matchMedia('(prefers-reduced-motion: reduce)');
let origin = { x: innerWidth / 2, y: innerHeight / 2 };

function rememberOrigin({ target }: MouseEvent): void {
  if (!(target instanceof Element)) return;
  const { left, top, width, height } = (target.closest('button') ?? target).getBoundingClientRect();
  origin = { x: left + width / 2, y: top + height / 2 };
}

function sweep(client: GameClient): void {
  const { x, y } = origin;
  const farthestCorner = Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y));
  const radius = farthestCorner / GLOW_INNER_EDGE;
  const wave = document.createElement('div');
  wave.className = 'theme-wave';
  wave.style.cssText = `left:${x - radius}px;top:${y - radius}px;width:${radius * 2}px;height:${radius * 2}px`;
  const transition = document.startViewTransition(() => {
    root.dataset.theme = client;
    document.body.append(wave);
  });

  const endTransitionEarly = () => transition.skipTransition();
  const forwardClickSwallowedByRoot = ({ target, clientX, clientY }: MouseEvent) => {
    if (target !== root) return;
    document.elementFromPoint(clientX, clientY)?.closest('button')?.click();
  };
  addEventListener('pointerdown', endTransitionEarly, { once: true });
  addEventListener('click', forwardClickSwallowedByRoot);

  void transition.ready.then(
    () => {
      const at = `at ${x}px ${y}px`;
      root.animate(
        { clipPath: [`circle(0 ${at})`, `circle(${radius}px ${at})`] },
        { ...SWEEP, pseudoElement: '::view-transition-new(root)' },
      );
      wave.animate({ transform: ['scale(0)', 'scale(1)'] }, SWEEP);
    },
    () => undefined,
  );
  void transition.finished.then(() => {
    wave.remove();
    removeEventListener('pointerdown', endTransitionEarly);
    setTimeout(() => removeEventListener('click', forwardClickSwallowedByRoot), 500);
  });
}

export function restoreTheme(): void {
  root.dataset.theme = localStorage.getItem(LAST_THEME) ?? 'java';
}

export function followClient(): void {
  addEventListener('click', rememberOrigin, true);
  let started = false;
  followForever(() => {
    const client = activeClient.value;
    localStorage.setItem(LAST_THEME, client);
    if (root.dataset.theme !== client) {
      if (started && !reducedMotion.matches && 'startViewTransition' in document) sweep(client);
      else root.dataset.theme = client;
    }
    started = true;
  });
}
