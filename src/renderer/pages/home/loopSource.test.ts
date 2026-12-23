import assert from 'node:assert/strict';
import { mock, test } from 'node:test';
import { canPlayLoop, loopSource } from './loopSource';

test('sans décodeur H.264, la boucle n’est jamais créée', () => {
  assert.equal(canPlayLoop({ canPlayType: () => '' }), false);
  assert.equal(canPlayLoop({ canPlayType: () => 'probably' }), true);
});

test('hors du protocole tauri, la vidéo garde son adresse', async (t) => {
  const request = mock.method(globalThis, 'fetch');
  t.after(() => request.mock.restore());
  assert.equal(await loopSource('assets/accueil.mp4', 'file:'), 'assets/accueil.mp4');
  assert.equal(await loopSource('assets/accueil.mp4', 'http:'), 'assets/accueil.mp4');
  assert.equal(request.mock.callCount(), 0);
});

test('sous tauri, la vidéo passe par une adresse blob', async (t) => {
  const request = mock.method(globalThis, 'fetch', () => Promise.resolve(new Response('video')));
  t.after(() => request.mock.restore());
  assert.match(await loopSource('assets/accueil.mp4', 'tauri:'), /^blob:/);
});

test('sous tauri, une vidéo absente est une erreur', async (t) => {
  const request = mock.method(globalThis, 'fetch', () => Promise.resolve(new Response('', { status: 404 })));
  t.after(() => request.mock.restore());
  await assert.rejects(loopSource('assets/accueil.mp4', 'tauri:'), /404/);
});
