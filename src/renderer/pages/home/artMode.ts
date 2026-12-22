export interface ArtInput {
  failed: boolean;
  reduced: boolean;
  hidden: boolean;
  running: boolean;
}

export type ArtMode = 'still' | 'paused' | 'playing';

export function artMode({ failed, reduced, hidden, running }: ArtInput): ArtMode {
  if (failed || reduced) return 'still';
  return hidden || running ? 'paused' : 'playing';
}
