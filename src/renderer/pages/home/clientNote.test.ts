import { expect, test } from 'bun:test';
import { clientNote, type ClientNoteInput } from './clientNote';

const note = (input: Partial<ClientNoteInput>) =>
  clientNote({ client: 'java', offline: false, installed: false, running: false, ...input });

test('un compte hors ligne lit pourquoi il reste sur Java, quel que soit le reste', () => {
  expect(note({ offline: true, running: true })).toMatch(/hors ligne joue avec Java/);
});

test('en jeu, le changement est annoncé pour la prochaine partie', () => {
  expect(note({ client: 'horizon', running: true })).toMatch(/prochain lancement/);
});

test('l’installation n’est annoncée que si Horizon est choisi et absent', () => {
  expect(note({ client: 'horizon' })).toMatch(/s’installera/);
  expect(note({ client: 'horizon', installed: true })).not.toMatch(/s’installera/);
  expect(note({})).not.toMatch(/s’installera/);
});

test('sans rien à signaler, la note reste vide', () => {
  expect(note({})).toBe('');
});
