import { computed, signal } from '../util/reactive.svelte';
import type { PlayOutcome } from '../../ipc/contract';
import { toast } from '../ui';
import { api } from './api';
import { log } from './console';
import { location } from './navigation';
import { activeAccount, applySession, openAccounts } from './session';
import { refreshStats } from './stats';

export type TaskKind = 'play' | 'sync' | 'repair' | 'login';

export const activeTask = signal<TaskKind | null>(null);
export const taskProgress = signal(0);
export const gameRunning = signal(false);
export const gameOpening = signal(false);
export const playError = signal<string | null>(null);
export const isBusy = computed(() => activeTask.value !== null);

const completedListeners = new Set<(kind: TaskKind, ok: boolean) => void>();

export function onTaskCompleted(listener: (kind: TaskKind, ok: boolean) => void): () => void {
  completedListeners.add(listener);
  return () => completedListeners.delete(listener);
}

function isErrorShownByHome(kind: TaskKind): boolean {
  return kind === 'play' && location.value.page === 'home' && activeAccount.value !== null;
}

async function runTask(kind: TaskKind, failureLabel: string, work: () => Promise<boolean>): Promise<boolean> {
  if (activeTask.value) {
    toast('Une autre action est déjà en cours.', 'info');
    return false;
  }
  activeTask.value = kind;
  playError.value = null;
  taskProgress.value = 0;
  let ok = false;
  try {
    ok = await work();
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    log(`${failureLabel} : ${message}`, 'error');
    if (kind === 'play') playError.value = message;
    if (!isErrorShownByHome(kind)) toast(message, 'error');
  } finally {
    activeTask.value = null;
    taskProgress.value = 0;
  }
  for (const listener of completedListeners) listener(kind, ok);
  return ok;
}

async function reopenAccountsIfSignedOut(): Promise<void> {
  applySession(await api.authGetSession());
  if (!activeAccount.value) openAccounts();
}

export function play(start: () => Promise<PlayOutcome> = api.play): Promise<boolean> {
  if (!activeAccount.value) {
    openAccounts();
    return Promise.resolve(false);
  }
  return runTask('play', 'Erreur', async () => {
    log('Lancement en cours…', 'info');
    try {
      const outcome = await start();
      if (!outcome.launched) toast(outcome.message, 'info');
      return outcome.launched;
    } catch (error) {
      await reopenAccountsIfSignedOut();
      throw error;
    }
  });
}

export function syncPack(): Promise<boolean> {
  return runTask('sync', 'Erreur de synchronisation', async () => {
    log('Synchronisation du pack en cours…', 'info');
    await api.syncMods();
    log('Pack synchronisé.', 'success');
    toast('Pack à jour.');
    return true;
  });
}

export function repairInstall(): Promise<boolean> {
  return runTask('repair', 'Erreur de réparation', async () => {
    log('Réparation de l’installation en cours…', 'info');
    const result = await api.repair();
    log(result.summary, 'success');
    toast(result.summary);
    return true;
  });
}

export function playJava(): Promise<boolean> {
  return play(api.playJava);
}

export function repairHorizon(): Promise<boolean> {
  return runTask('repair', 'Erreur de réparation d’Horizon', async () => {
    await api.repairHorizon();
    toast('Horizon est réparé.');
    return true;
  });
}

export function loginMicrosoft(): Promise<boolean> {
  return runTask('login', 'Erreur de connexion', async () => {
    const profile = await api.authLogin();
    applySession(await api.authGetSession(), `Connecté en tant que ${profile.name}.`);
    return true;
  });
}

export function wireTaskEvents(): void {
  api.onProgress((value) => {
    taskProgress.value = Math.round(Math.max(0, Math.min(1, value)) * 100);
  });
  api.onHorizonCrashed(() => {
    playError.value = 'Horizon s’est arrêté sur une erreur.';
  });
  api.onGameState(({ running, opening, closedBecause }) => {
    const wasOpening = gameOpening.value;
    const wasRunning = gameRunning.value;
    gameRunning.value = running;
    gameOpening.value = opening;
    if (closedBecause) playError.value = closedBecause;
    if (opening && !wasOpening) toast("Minecraft s'ouvre, ça peut prendre quelques minutes.", 'info');
    if (running && !opening && (wasOpening || !wasRunning)) log('Minecraft est lancé.', 'success');
    void refreshStats();
  });
}
