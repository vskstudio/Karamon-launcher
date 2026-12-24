import type { ShopOffer } from '../../../ipc/contract';
import { formatNumber } from '../../util/format';

export function packSubtitle(offer: ShopOffer, first: boolean): string {
  if (offer.bonus > 0) return `dont ${formatNumber(offer.bonus)} offerts`;
  return first ? 'Pour commencer' : '';
}

export function recapTitle(offer: ShopOffer): string {
  return offer.kind === 'subscription' ? offer.name : `${formatNumber(offer.lumis)} Lumis`;
}

export function recapSubtitle(offer: ShopOffer): string {
  if (offer.kind === 'subscription') return 'Abonnement mensuel, sans engagement';
  return packSubtitle(offer, false);
}

export function paidTitle(offer: ShopOffer): string {
  if (offer.kind === 'subscription') return 'Bienvenue dans le Pass !';
  return `+${formatNumber(offer.lumis)} Lumis`;
}

export function paidText(offer: ShopOffer, playerName: string): string {
  if (offer.kind === 'subscription') {
    return offer.lumis > 0
      ? `Tes ${formatNumber(offer.lumis)} Lumis et les avantages du Pass arrivent en jeu sur ${playerName} dans quelques secondes.`
      : `Les avantages du Pass arrivent en jeu sur ${playerName} dans quelques secondes.`;
  }
  return `Ils arrivent en jeu sur ${playerName} dans quelques secondes.`;
}
