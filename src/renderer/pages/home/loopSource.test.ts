import { afterAll, afterEach, expect, spyOn, test } from 'bun:test';
import { canPlayLoop, loopSource } from './loopSource.ts';

const request = spyOn(globalThis, 'fetch');
afterEach(() => {
  request.mockReset();
});
afterAll(() => {
  request.mockRestore();
});

test('sans décodeur H.264, la boucle n’est jamais créée', () => {
  expect(canPlayLoop({ canPlayType: () => '' })).toBe(false);
  expect(canPlayLoop({ canPlayType: () => 'probably' })).toBe(true);
});

test('hors du protocole tauri, la vidéo garde son adresse', async () => {
  expect(await loopSource('assets/accueil.mp4', 'file:')).toBe('assets/accueil.mp4');
  expect(await loopSource('assets/accueil.mp4', 'http:')).toBe('assets/accueil.mp4');
  expect(request).not.toHaveBeenCalled();
});

test('sous tauri, la vidéo passe par une adresse blob', async () => {
  request.mockResolvedValue(new Response('video'));
  expect(await loopSource('assets/accueil.mp4', 'tauri:')).toMatch(/^blob:/);
});

test('sous tauri, une vidéo absente est une erreur', async () => {
  request.mockResolvedValue(new Response('', { status: 404 }));
  await expect(loopSource('assets/accueil.mp4', 'tauri:')).rejects.toThrow(/404/);
});
