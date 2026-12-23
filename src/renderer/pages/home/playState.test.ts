import assert from 'node:assert/strict';
import { test } from 'node:test';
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
  assert.deepEqual([0, 64, 100].map(labelAt), ['Vérification…', 'Mise à jour · 64 %', 'Lancement…']);
  assert.equal(playState({ ...idle, task: 'repair', progress: 20 }).label, 'Réparation · 20 %');
});

test('une erreur affiche sa cause et propose de réessayer, sauf pendant une nouvelle tentative', () => {
  const failed = { ...idle, error: 'Connexion interrompue' };
  assert.deepEqual(playState(failed), { kind: 'error', label: 'Réessayer', status: 'Connexion interrompue' });
  assert.equal(playState({ ...failed, task: 'play' }).kind, 'busy');
});

test('un serveur hors ligne n’empêche ni de jouer ni de se connecter', () => {
  assert.deepEqual(playState({ ...idle, server: 'offline' }), { kind: 'ready', label: 'Jouer', status: 'Serveur hors ligne' });
  assert.deepEqual(playState({ ...idle, server: 'offline', signedIn: false }), {
    kind: 'signedOut',
    label: 'Se connecter',
    status: 'Serveur hors ligne',
  });
});

test('la scène de Noël couvre décembre seulement', () => {
  assert.deepEqual([new Date(2026, 10, 30), new Date(2026, 11, 1), new Date(2026, 11, 31), new Date(2027, 0, 1)].map(isChristmas), [
    false,
    true,
    true,
    false,
  ]);
});

test('tant que la fenêtre du jeu n’est pas là, le bouton dit que Minecraft s’ouvre', () => {
  const opening = playState({ ...idle, running: true, opening: true });
  assert.deepEqual([opening.kind, opening.label], ['running', "Minecraft s'ouvre…"]);
  assert.equal(playState({ ...idle, running: true }).label, 'En jeu · Autre compte');
});
