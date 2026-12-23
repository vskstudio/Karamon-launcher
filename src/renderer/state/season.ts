import { signal } from '../util/reactive.svelte';

export interface Season {
  name: string;
  endsAt: number;
  wikiSlug: string;
}

export const currentSeason: Season = {
  name: 'Saison 2',
  endsAt: Date.UTC(2027, 0, 31, 23, 0, 0),
  wikiSlug: 'fin-de-saison',
};

const MINUTE_MS = 60_000;

export const now = signal(Date.now());

const ticking = setInterval(() => {
  now.value = Date.now();
  if (now.value >= currentSeason.endsAt) clearInterval(ticking);
}, MINUTE_MS);

export interface Countdown {
  days: number;
  hours: number;
}

export function countdownTo(endsAt: number, at: number): Countdown | null {
  const left = endsAt - at;
  if (left <= 0) return null;
  return {
    days: Math.floor(left / 86_400_000),
    hours: Math.floor(left / 3_600_000) % 24,
  };
}

export function formatCountdown({ days, hours }: Countdown): string {
  return `${days} j ${String(hours).padStart(2, '0')} h`;
}
