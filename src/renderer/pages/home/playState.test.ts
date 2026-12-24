import { expect, test } from 'bun:test';
import { isChristmas, playState, type PlayInput } from './playState.ts';

const idle: PlayInput = {
  task: null,
  progress: 0,
  lastStatus: 'Pack synchronisé.',
  error: null,
  running: false,
  opening: false,
  signedIn: true,
  server: 'online',
  outdatedPack: null,
};

test('le bouton suit la vérification, la mise à jour puis le lancement', () => {
  const labelAt = (progress: number) => playState({ ...idle, task: 'play', progress }).label;
  expect([0, 64, 100].map(labelAt)).toEqual(['Vérification…', 'Mise à jour · 64 %', 'Lancement…']);
  expect(playState({ ...idle, task: 'repair', progress: 20 }).label).toBe('Réparation · 20 %');
});

test('une erreur affiche sa cause et propose de réessayer, sauf pendant une nouvelle tentative', () => {
  const failed = { ...idle, error: 'Connexion interrompue' };
  expect(playState(failed)).toEqual({ kind: 'error', label: 'Réessayer', status: 'Connexion interrompue' });
  expect(playState({ ...failed, task: 'play' }).kind).toBe('busy');
});

test('un serveur hors ligne n’empêche ni de jouer ni de se connecter', () => {
  expect(playState({ ...idle, server: 'offline' })).toEqual({ kind: 'ready', label: 'Jouer', status: 'Serveur hors ligne' });
  expect(playState({ ...idle, server: 'offline', signedIn: false })).toEqual({
    kind: 'signedOut',
    label: 'Se connecter',
    status: 'Serveur hors ligne',
  });
});

test('la scène de Noël couvre décembre seulement', () => {
  expect([new Date(2026, 10, 30), new Date(2026, 11, 1), new Date(2026, 11, 31), new Date(2027, 0, 1)].map(isChristmas)).toEqual([
    false,
    true,
    true,
    false,
  ]);
});

test('tant que la fenêtre du jeu n’est pas là, le bouton dit que Minecraft s’ouvre', () => {
  const opening = playState({ ...idle, running: true, opening: true });
  expect([opening.kind, opening.label]).toEqual(['running', "Minecraft s'ouvre…"]);
  expect(playState({ ...idle, running: true }).label).toBe('En jeu · Autre compte');
});
