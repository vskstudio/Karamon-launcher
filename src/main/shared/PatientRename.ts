import fs from 'node:fs';
import { setTimeout as sleep } from 'node:timers/promises';

const HELD_BY_ANOTHER_PROGRAM = new Set(['EPERM', 'EACCES', 'EBUSY']);
const RETRY_DELAYS_MS = [100, 300, 1000, 2000];

export async function renameOnceReleased(
  from: string,
  to: string,
  rename: (from: string, to: string) => Promise<void> = fs.promises.rename,
  delaysMs: number[] = RETRY_DELAYS_MS,
): Promise<void> {
  for (const delay of delaysMs) {
    try {
      return await rename(from, to);
    } catch (e) {
      if (!HELD_BY_ANOTHER_PROGRAM.has((e as NodeJS.ErrnoException).code ?? '')) throw e;
      await sleep(delay);
    }
  }
  return rename(from, to);
}
