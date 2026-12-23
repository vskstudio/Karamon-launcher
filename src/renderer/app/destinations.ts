import type { PageId } from '../state/navigation';
import type { PixelIconName } from '../ui';

export type DestinationSection = 'play' | 'me' | 'install';

export interface Destination {
  id: PageId;
  label: string;
  pixel: PixelIconName;
  section: DestinationSection;
}

export const sections: readonly { id: DestinationSection; label: string }[] = [
  { id: 'play', label: 'Jouer' },
  { id: 'me', label: 'Moi' },
  { id: 'install', label: 'Installation' },
];

export const destinations: readonly Destination[] = [
  { id: 'home', label: 'Accueil', pixel: 'emblem', section: 'play' },
  { id: 'wiki', label: 'Wiki', pixel: 'spellbook', section: 'play' },
  { id: 'shop', label: 'Boutique', pixel: 'shop', section: 'me' },
  { id: 'account', label: 'Compte', pixel: 'profile', section: 'me' },
  { id: 'skins', label: 'Skins', pixel: 'players', section: 'me' },
  { id: 'captures', label: 'Captures', pixel: 'compass', section: 'me' },
  { id: 'pack', label: 'Modpack', pixel: 'chest', section: 'install' },
  { id: 'tools', label: 'Outils', pixel: 'key', section: 'install' },
  { id: 'settings', label: 'Réglages', pixel: 'gear', section: 'install' },
];
