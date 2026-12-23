import { expect, test } from 'bun:test';
import { routes } from '../ipc/contract.ts';
import { launcherBridge, type TauriGlobal } from './LauncherBridge.ts';

function bridgeTo(answer: () => Promise<unknown>) {
  const calls: unknown[] = [];
  const listeners = new Map<string, (event: { payload: unknown }) => void>();
  const tauri: TauriGlobal = {
    core: {
      invoke: (command, args) => {
        calls.push([command, args]);
        return answer();
      },
    },
    event: { listen: async (name, listener) => listeners.set(name, listener) },
  };
  return { api: launcherBridge(routes, tauri), calls, listeners };
}

test('every request goes through the single Rust command', async () => {
  const { api, calls } = bridgeTo(async () => ({ ok: true, value: 'contenu' }));
  expect(await api.readCrash('crash-1.txt')).toBe('contenu');
  api.minimize();
  expect(calls).toEqual([
    ['request', { channel: 'crashes:read', input: 'crash-1.txt' }],
    ['request', { channel: 'window:minimize', input: null }],
  ]);
});

test('a refusal from Rust keeps its message', async () => {
  const { api } = bridgeTo(async () => ({ ok: false, message: 'Dossier illisible' }));
  await expect(api.getConfig()).rejects.toThrow('Dossier illisible');
});

test('a request Rust cannot answer never shows a technical error', async () => {
  const { api } = bridgeTo(() => Promise.reject(new Error('IPC closed')));
  await expect(api.getConfig()).rejects.toThrow('Redémarre-le');
});

test('events hand over their payload alone', () => {
  const { api, listeners } = bridgeTo(async () => null);
  const received: string[] = [];
  api.onStatus((line) => received.push(line));
  listeners.get('status:update')?.({ payload: 'Prêt' });
  expect(received).toEqual(['Prêt']);
});
