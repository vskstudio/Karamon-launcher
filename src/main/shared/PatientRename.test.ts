import assert from 'node:assert/strict';
import { test } from 'node:test';
import { renameOnceReleased } from './PatientRename.ts';

function failing(code: string, times: number): { rename: () => Promise<void>; calls: () => number } {
  let calls = 0;
  return {
    rename: async () => {
      calls++;
      if (calls <= times) throw Object.assign(new Error(code), { code });
    },
    calls: () => calls,
  };
}

test('un dossier tenu un instant par un antivirus est renommé à la tentative suivante', async () => {
  const { rename, calls } = failing('EPERM', 2);
  await renameOnceReleased('a', 'b', rename, [0, 0, 0]);
  assert.equal(calls(), 3);
});

test('un dossier qui reste bloqué remonte son erreur', async () => {
  const { rename, calls } = failing('EBUSY', 10);
  await assert.rejects(renameOnceReleased('a', 'b', rename, [0, 0]), /EBUSY/);
  assert.equal(calls(), 3);
});

test('un disque plein n’est pas retenté', async () => {
  const { rename, calls } = failing('ENOSPC', 10);
  await assert.rejects(renameOnceReleased('a', 'b', rename, [0, 0]), /ENOSPC/);
  assert.equal(calls(), 1);
});
