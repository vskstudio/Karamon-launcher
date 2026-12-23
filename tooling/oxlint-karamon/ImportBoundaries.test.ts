import assert from 'node:assert/strict';
import { test } from 'node:test';
import { crossedBoundary } from './ImportBoundaries.ts';

test('l’interface ne lit jamais le code du processus principal, même pour un type', () => {
  const crossed = { from: 'renderer', to: 'main/features' };
  assert.deepEqual(crossedBoundary('/repo/src/renderer/state/play.ts', '../../main/features/play/PlayActions.ts', false), crossed);
  assert.deepEqual(crossedBoundary('/repo/src/renderer/state/play.ts', '../../main/features/play/PlayActions.ts', true), crossed);
  assert.equal(crossedBoundary('/repo/src/renderer/state/play.ts', '../../ipc/contract', false), null);
});

test('le contrat IPC décrit le processus principal sans en charger le code', () => {
  assert.equal(crossedBoundary('/repo/src/ipc/contract.ts', '../main/features/play/PlayActions.ts', true), null);
  assert.deepEqual(crossedBoundary('/repo/src/ipc/contract.ts', '../main/features/play/PlayActions.ts', false), {
    from: 'ipc',
    to: 'main/features',
  });
});

test('le code commun ignore les fonctionnalités, qui ignorent l’assemblage', () => {
  assert.deepEqual(crossedBoundary('/repo/src/main/shared/ZipReader.ts', '../features/java/JavaDetector.ts', false), {
    from: 'main/shared',
    to: 'main/features',
  });
  assert.deepEqual(crossedBoundary('/repo/src/main/features/play/PlayActions.ts', '../../KaramonApp.ts', true), {
    from: 'main/features',
    to: 'main',
  });
  assert.equal(crossedBoundary('/repo/src/main/KaramonApp.ts', './features/play/PlayActions.ts', false), null);
});

test('le pont Tauri assemble l’interface sans toucher au processus Electron', () => {
  assert.equal(crossedBoundary('/repo/src/tauri/main.ts', '../renderer/main.tsx', false), null);
  assert.deepEqual(crossedBoundary('/repo/src/tauri/main.ts', '../main/KaramonApp.ts', false), { from: 'tauri', to: 'main' });
});

test('un paquet externe ne relève pas des frontières', () => {
  assert.equal(crossedBoundary('/repo/src/shared/Karamon.ts', 'electron', false), null);
});
