import bubble from '../assets/icons/bubble.png';
import calendar from '../assets/icons/calendar.png';
import chest from '../assets/icons/chest.png';
import compass from '../assets/icons/compass.png';
import emblem from '../assets/icons/emblem.png';
import gear from '../assets/icons/gear.png';
import gift from '../assets/icons/gift.png';
import globe from '../assets/icons/globe.png';
import key from '../assets/icons/key.png';
import lightning from '../assets/icons/lightning.png';
import magnifier from '../assets/icons/magnifier.png';
import players from '../assets/icons/players.png';
import pokeball from '../assets/icons/pokeball.png';
import profile from '../assets/icons/profile.png';
import shield from '../assets/icons/shield.png';
import shop from '../assets/icons/shop.png';
import spellbook from '../assets/icons/spellbook.png';
import koinKit from '../assets/kit/koin.png';
import starKit from '../assets/kit/star.png';
import lockKit from '../assets/kit/lock.png';

export const pixelIcons = {
  bubble,
  calendar,
  chest,
  compass,
  emblem,
  gear,
  gift,
  globe,
  key,
  lightning,
  magnifier,
  players,
  pokeball,
  profile,
  shield,
  shop,
  spellbook,
  lumis: koinKit,
  sparkle: starKit,
  lock: lockKit,
} as const;

export type PixelIconName = keyof typeof pixelIcons;
