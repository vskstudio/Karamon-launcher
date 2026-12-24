const OFFLINE_NAME_PATTERN = /^[A-Za-z0-9_]{3,16}$/;

const OFFLINE_NAME_MIN = 3;
export const OFFLINE_NAME_MAX = 16;

export function offlineNameProblem(name: string): string | null {
  if (name.length === 0) return 'Choisis un pseudo.';
  if (/[^A-Za-z0-9_]/.test(name)) {
    return /\s/.test(name) ? 'Pas d’espace : lettres, chiffres et _ seulement.' : 'Lettres sans accent, chiffres et _ seulement.';
  }
  if (OFFLINE_NAME_PATTERN.test(name)) return null;
  return name.length < OFFLINE_NAME_MIN ? `Au moins ${OFFLINE_NAME_MIN} caractères.` : `${OFFLINE_NAME_MAX} caractères au plus.`;
}

export const OFFLINE_NAME_TAKEN = 'Ce pseudo appartient à un compte Minecraft officiel : choisis-en un autre.';
