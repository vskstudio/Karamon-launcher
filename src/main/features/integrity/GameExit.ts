const FROZEN_WINDOW_CLOSED = 0xcfffffff;

const WINDOWS_EXIT_LABELS = new Map<number, string>([
  [FROZEN_WINDOW_CLOSED, 'fenêtre figée, fermée par Windows'],
  [0xc0000005, 'accès mémoire interdit'],
  [0xc0000409, 'arrêt brutal'],
]);

export const OUT_OF_MEMORY_SUMMARY = "Le PC n'avait plus assez de mémoire libre pour Java";

export function exitLabel(code: number | null): string {
  const label = code === null ? undefined : WINDOWS_EXIT_LABELS.get(code);
  return label ? `code ${code}, ${label}` : `code ${code}`;
}

export function exitAdvice(code: number | null, crashSummary: readonly string[]): string | null {
  if (crashSummary.includes(OUT_OF_MEMORY_SUMMARY)) {
    return `${OUT_OF_MEMORY_SUMMARY}. Ferme ton navigateur et les autres jeux, puis baisse la mémoire allouée dans les réglages.`;
  }
  if (code === FROZEN_WINDOW_CLOSED) {
    return 'Windows a fermé Minecraft pendant un chargement. Au prochain lancement, attends sans cliquer dans la fenêtre. Si ça recommence, choisis Graphismes Léger dans les réglages.';
  }
  return null;
}
