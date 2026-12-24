import type { Subprocess } from 'bun';
import { LAUNCHER_LOG } from './launcher-data.ts';

const DEADLINE_MS = 90_000;

export const INTERFACE_SHOWN = 'Interface affichée.';

export async function until(what: string, done: () => boolean | Promise<boolean>): Promise<void> {
  const deadline = Date.now() + DEADLINE_MS;
  while (!(await done())) {
    if (Date.now() > deadline) throw new Error(`Toujours pas après ${DEADLINE_MS / 1000} s : ${what}`);
    await Bun.sleep(500);
  }
}

async function loggedAfter(offset: number): Promise<string> {
  const log = Bun.file(LAUNCHER_LOG);
  return (await log.exists()) ? log.slice(offset).text() : '';
}

export async function startUntilLogged(executable: string, messages: readonly string[]): Promise<Subprocess> {
  const alreadyLogged = Bun.file(LAUNCHER_LOG).size;
  const launcher = Bun.spawn([executable], { stdio: ['ignore', 'inherit', 'inherit'], windowsHide: true });
  const allLogged = async (): Promise<boolean> => {
    const stopped = launcher.exitCode ?? launcher.signalCode;
    if (stopped !== null) throw new Error(`Le launcher s'est arrêté : code ${stopped}`);
    const logged = await loggedAfter(alreadyLogged);
    return messages.every((message) => logged.includes(message));
  };
  try {
    await until(`${messages.join(' ')} dans le journal`, allLogged);
  } finally {
    console.log(await loggedAfter(alreadyLogged));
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
