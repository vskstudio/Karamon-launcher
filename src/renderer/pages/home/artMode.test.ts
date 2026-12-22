import assert from 'node:assert/strict';
import { test } from 'node:test';
import { artMode } from './artMode.ts';

const visible = { failed: false, reduced: false, hidden: false, running: false };

test('le fond joue sur l’accueil visible et se met en pause fenêtre cachée ou jeu lancé', () => {
  assert.equal(artMode(visible), 'playing');
  assert.equal(artMode({ ...visible, hidden: true }), 'paused');
  assert.equal(artMode({ ...visible, running: true }), 'paused');
});

test('l’image fixe remplace la vidéo illisible ou en mouvement réduit', () => {
  assert.equal(artMode({ ...visible, failed: true }), 'still');
  assert.equal(artMode({ ...visible, reduced: true, running: true }), 'still');
});
