import type { JavaCandidate } from '../../../ipc/contract';

export type JavaSearch = { status: 'loading' } | { status: 'ready'; candidates: JavaCandidate[] } | { status: 'error' };

export interface JavaSummary {
  value: string;
  hint?: string;
  tone: 'default' | 'warning';
}

export function javaSummary(search: JavaSearch, chosenPath: string): JavaSummary {
  if (search.status === 'loading') return { value: '…', tone: 'default' };
  if (search.status === 'error') return { value: 'Inconnu', hint: 'La recherche de Java a échoué.', tone: 'default' };
  const chosen = chosenPath ? search.candidates.find((candidate) => candidate.path === chosenPath) : search.candidates[0];
  if (chosen) {
    const origin = chosenPath ? 'choisi dans les réglages' : 'détecté automatiquement';
    return { value: `Java ${chosen.version}`, hint: `${chosen.vendor}, ${origin}`, tone: 'default' };
  }
  if (chosenPath) return { value: 'Chemin personnalisé', hint: chosenPath, tone: 'default' };
  return { value: 'Aucun Java détecté', hint: 'Installé automatiquement au lancement.', tone: 'warning' };
}
