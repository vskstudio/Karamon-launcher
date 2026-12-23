import assert from 'node:assert/strict';
import { test } from 'node:test';
import { clientNote, type ClientNoteInput } from './clientNote';

const note = (input: Partial<ClientNoteInput>) =>
  clientNote({ client: 'java', offline: false, installed: false, running: false, ...input });

test('un compte hors ligne lit pourquoi il reste sur Java, quel que soit le reste', () => {
  assert.match(note({ offline: true, running: true }), /hors ligne joue avec Java/);
});

test('en jeu, le changement est annoncé pour la prochaine partie', () => {
  assert.match(note({ client: 'horizon', running: true }), /prochain lancement/);
});

test('l’installation n’est annoncée que si Horizon est choisi et absent', () => {
  assert.match(note({ client: 'horizon' }), /s’installera/);
  assert.doesNotMatch(note({ client: 'horizon', installed: true }), /s’installera/);
  assert.doesNotMatch(note({}), /s’installera/);
});
