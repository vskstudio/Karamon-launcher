import { spawn, type ChildProcess } from 'node:child_process';
import { existsSync, readFileSync, statSync } from 'node:fs';
import { setTimeout as sleep } from 'node:timers/promises';
import { Paths } from '../src/main/shared/Paths.ts';

const LOG = Paths.default().launcherLog;
const DEADLINE_MS = 90_000;

export const INTERFACE_SHOWN = 'Interface affichée.';

export async function until(what: string, done: () => boolean): Promise<void> {
  const deadline = Date.now() + DEADLINE_MS;
  while (!done()) {
    if (Date.now() > deadline) throw new Error(`Toujours pas après ${DEADLINE_MS / 1000} s : ${what}`);
    await sleep(500);
  }
}

export async function startUntilLogged(executable: string, messages: readonly string[]): Promise<ChildProcess> {
  const alreadyLogged = existsSync(LOG) ? statSync(LOG).size : 0;
  const logged = () => (existsSync(LOG) ? readFileSync(LOG).subarray(alreadyLogged).toString('utf8') : '');
  const launcher = spawn(executable, { stdio: 'inherit', windowsHide: true });
  let stopped: string | null = null;
  launcher.on('error', (cause) => {
    stopped = cause.message;
  });
  launcher.on('exit', (code, signal) => {
    stopped = `code ${code ?? signal}`;
  });
  const allLogged = (): boolean => {
    if (stopped !== null) throw new Error(`Le launcher s'est arrêté : ${stopped}`);
    return messages.every((message) => logged().includes(message));
  };
  try {
    await until(`${messages.join(' ')} dans le journal`, allLogged);
  } finally {
    console.log(logged());
  }
  return launcher;
}

if (import.meta.main) {
  const executable = process.argv[2];
  if (!executable) {
    console.error('usage: bun scripts/launcher-run.ts <launcher installé>');
    process.exit(1);
  }
  const launcher = await startUntilLogged(executable, [INTERFACE_SHOWN]);
  launcher.kill();
  console.log('✓ Le launcher démarre et affiche son interface.');
  process.exit(0);
}
