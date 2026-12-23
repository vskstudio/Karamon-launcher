import type { UpdateCheckResult } from '../../../ipc/contract';

export interface UpdateView {
  text: string;
  tone: 'default' | 'success' | 'danger';
  installLabel: string | null;
}

export const NOTHING_CHECKED: UpdateView = { text: 'Vérifie si une nouvelle version existe.', tone: 'default', installLabel: null };

export function viewOfFailure(error: unknown): UpdateView {
  return { text: `Erreur : ${error instanceof Error ? error.message : String(error)}`, tone: 'danger', installLabel: null };
}

export function viewOfCheck(result: UpdateCheckResult): UpdateView {
  switch (result.status) {
    case 'no-update':
      return { text: `À jour, version ${result.currentVersion}.`, tone: 'success', installLabel: null };
    case 'downloading':
      return { text: `Version ${result.version} en cours de téléchargement.`, tone: 'default', installLabel: null };
    case 'downloaded':
      return { text: `Version ${result.version} prête.`, tone: 'success', installLabel: 'Redémarrer' };
    case 'available':
      return {
        text: `Version ${result.version} disponible, installe le .dmg de la dernière release.`,
        tone: 'default',
        installLabel: 'Télécharger',
      };
    case 'unsupported':
      return { text: 'Indisponible en mode développement.', tone: 'default', installLabel: null };
  }
}
