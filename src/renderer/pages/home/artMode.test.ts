import { expect, test } from 'bun:test';
import { artMode } from './artMode.ts';

const visible = { failed: false, reduced: false, hidden: false, running: false };

test('le fond joue sur l’accueil visible et se met en pause fenêtre cachée ou jeu lancé', () => {
  expect(artMode(visible)).toBe('playing');
  expect(artMode({ ...visible, hidden: true })).toBe('paused');
  expect(artMode({ ...visible, running: true })).toBe('paused');
});

test('l’image fixe remplace la vidéo illisible ou en mouvement réduit', () => {
  expect(artMode({ ...visible, failed: true })).toBe('still');
  expect(artMode({ ...visible, reduced: true, running: true })).toBe('still');
});
