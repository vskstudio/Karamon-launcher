import { expect, test } from 'bun:test';
import { crossedBoundary } from './ImportBoundaries.ts';

test('l’interface parle à Rust par le contrat, sans connaître Tauri', () => {
  expect(crossedBoundary('/repo/src/renderer/state/play.ts', '../../ipc/contract')).toBeNull();
  expect(crossedBoundary('/repo/src/renderer/state/play.ts', '../../tauri/bridge.ts')).toEqual({ from: 'renderer', to: 'tauri' });
});

test('le contrat ignore l’interface qui s’en sert', () => {
  expect(crossedBoundary('/repo/src/ipc/contract.ts', '../shared/GameClient.ts')).toBeNull();
  expect(crossedBoundary('/repo/src/ipc/contract.ts', '../renderer/state/play.ts')).toEqual({ from: 'ipc', to: 'renderer' });
});

test('le pont Tauri assemble l’interface', () => {
  expect(crossedBoundary('/repo/src/tauri/main.ts', '../renderer/main.ts')).toBeNull();
});

test('un paquet externe ne relève pas des frontières', () => {
  expect(crossedBoundary('/repo/src/shared/Karamon.ts', 'svelte')).toBeNull();
});
