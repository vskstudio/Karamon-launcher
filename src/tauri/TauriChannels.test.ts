import assert from 'node:assert/strict';
import { test } from 'node:test';
import { routes } from '../ipc/contract.ts';
import { bridgeRoutes } from '../preload/LauncherBridge.ts';
import { tauriChannels, type TauriGlobal } from './TauriChannels.ts';

function bridgeTo(answer: unknown) {
  const calls: unknown[] = [];
  const listeners = new Map<string, (event: { payload: unknown }) => void>();
  const tauri: TauriGlobal = {
    core: {
      invoke: async (command, args) => {
        calls.push([command, args]);
        return answer;
      },
    },
    event: { listen: async (name, listener) => listeners.set(name, listener) },
  };
  return { api: bridgeRoutes(routes, tauriChannels(tauri)), calls, listeners };
}

test('every request goes through the single Rust command', async () => {
  const { api, calls } = bridgeTo({ ok: true, value: 'contenu' });
  assert.equal(await api.readCrash('crash-1.txt'), 'contenu');
  api.minimize();
  assert.deepEqual(calls, [
    ['request', { channel: 'crashes:read', input: 'crash-1.txt' }],
    ['request', { channel: 'window:minimize', input: null }],
  ]);
});

test('a refusal from Rust keeps its message', async () => {
  const { api } = bridgeTo({ ok: false, message: 'Dossier illisible' });
  await assert.rejects(api.getConfig(), { message: 'Dossier illisible' });
});

test('events hand over their payload alone', () => {
  const { api, listeners } = bridgeTo(null);
  const received: string[] = [];
  api.onStatus((line) => received.push(line));
  listeners.get('status:update')?.({ payload: 'Prêt' });
  assert.deepEqual(received, ['Prêt']);
});
