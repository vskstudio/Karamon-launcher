export interface PlayInput {
  task: 'play' | 'sync' | 'repair' | 'login' | null;
  progress: number;
  lastStatus: string;
  error: string | null;
  running: boolean;
  opening: boolean;
  signedIn: boolean;
  server: 'unknown' | 'online' | 'offline';
  outdatedPack: string | null;
}

export interface PlayState {
  kind: 'busy' | 'error' | 'running' | 'signedOut' | 'ready';
  label: string;
  status: string;
}

function busyLabel(task: NonNullable<PlayInput['task']>, progress: number): string {
  if (task === 'login') return 'Connexion…';
  if (progress <= 0) return 'Vérification…';
  if (task === 'play' && progress >= 100) return 'Lancement…';
  return `${task === 'repair' ? 'Réparation' : 'Mise à jour'} · ${progress} %`;
}

export function playState(input: PlayInput): PlayState {
  const { task, progress, lastStatus, error, running, opening, signedIn, server, outdatedPack } = input;
  if (task) return { kind: 'busy', label: busyLabel(task, progress), status: lastStatus };
  if (error) return { kind: 'error', label: 'Réessayer', status: error };
  if (opening) return { kind: 'running', label: "Minecraft s'ouvre…", status: 'Le chargement peut prendre quelques minutes' };
  if (running) return { kind: 'running', label: 'En jeu · Autre compte', status: 'Minecraft est lancé' };
  const status = server === 'offline' ? 'Serveur hors ligne' : outdatedPack ? `Pack ${outdatedPack} à installer` : '';
  return signedIn ? { kind: 'ready', label: 'Jouer', status } : { kind: 'signedOut', label: 'Se connecter', status };
}

export function isChristmas(date: Date): boolean {
  return date.getMonth() === 11;
}
