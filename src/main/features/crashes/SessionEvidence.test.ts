import assert from 'node:assert/strict';
import { test } from 'node:test';
import fs from 'node:fs';
import path from 'node:path';
import { SessionEvidence } from './SessionEvidence.ts';
import { OUT_OF_MEMORY_SUMMARY } from '../integrity/GameExit.ts';
import { GameInstance } from '../../shared/GameInstance.ts';
import { makeTempDir } from '../../shared/TempDir.fixture.ts';

function summaryOf(hsErr: string, writtenAt = Date.now()): string[] {
  const dir = makeTempDir('karamon-evidence-');
  const log = path.join(dir, 'hs_err_pid4242.log');
  fs.writeFileSync(log, hsErr);
  fs.utimesSync(log, writtenAt / 1000, writtenAt / 1000);
  return new SessionEvidence(new GameInstance(dir), Date.now()).crashSummary();
}

test('un hs_err de mémoire insuffisante est expliqué au joueur', () => {
  assert.deepEqual(summaryOf('#\n# There is insufficient memory for the Java Runtime Environment to continue.\n'), [OUT_OF_MEMORY_SUMMARY]);
});

test('un crash natif nomme la bibliothèque fautive, avec des fins de ligne Windows', () => {
  const log = '# EXCEPTION_ACCESS_VIOLATION\r\n# Problematic frame:\r\n# C  [ig9icd64.dll+0x1a2b]\r\n#\r\n';
  assert.deepEqual(summaryOf(log), ['Crash natif dans C  [ig9icd64.dll+0x1a2b]']);
});

test('un hs_err d’une ancienne partie est ignoré', () => {
  assert.deepEqual(summaryOf('# There is insufficient memory for the Java Runtime Environment', Date.now() - 3_600_000), []);
});
