import type { GameClient } from '../../../shared/GameClient';

export interface ClientNoteInput {
  client: GameClient;
  offline: boolean;
  installed: boolean;
  running: boolean;
}

export function clientNote({ client, offline, installed, running }: ClientNoteInput): string {
  if (offline) return 'Ton compte hors ligne joue avec Java : Horizon demande un compte Microsoft avec Minecraft Java.';
  if (running) return 'Un changement comptera au prochain lancement.';
  if (client === 'horizon' && !installed) return 'Il s’installera quand tu cliqueras sur Jouer.';
  return 'Encore jeune, il demande un compte Microsoft avec Minecraft Java.';
}
