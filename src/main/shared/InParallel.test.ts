import assert from 'node:assert/strict';
import { test } from 'node:test';
import { setTimeout as sleep } from 'node:timers/promises';
import { inParallel } from './InParallel.ts';

test('traite tout sans dépasser le nombre de travailleurs', async () => {
  let running = 0;
  let peak = 0;
  const seen: number[] = [];
  await inParallel([1, 2, 3, 4, 5, 6, 7], 3, async (item) => {
    running++;
    peak = Math.max(peak, running);
    await sleep(2);
    seen.push(item);
    running--;
  });
  assert.deepEqual(
    seen.sort((a, b) => a - b),
    [1, 2, 3, 4, 5, 6, 7],
  );
  assert.equal(peak, 3);
});

test('après un échec, ne prend plus rien et attend les travaux en cours avant de le signaler', async () => {
  const started: string[] = [];
  let slowFinished = false;
  await assert.rejects(
    inParallel(['échoue', 'lent', 'jamais'], 2, async (item) => {
      started.push(item);
      if (item === 'échoue') throw new Error('coupure');
      await sleep(15);
      slowFinished = true;
    }),
    /coupure/,
  );
  assert.equal(slowFinished, true);
  assert.deepEqual(started, ['échoue', 'lent']);
});
