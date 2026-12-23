import assert from 'node:assert/strict';
import { test } from 'node:test';
import { OUT_OF_MEMORY_SUMMARY, exitAdvice, exitLabel } from './GameExit.ts';

test('les codes de Windows sont expliqués, les autres restent tels quels', () => {
  assert.equal(exitLabel(3489660927), 'code 3489660927, fenêtre figée, fermée par Windows');
  assert.equal(exitLabel(3221226505), 'code 3221226505, arrêt brutal');
  assert.equal(exitLabel(3221225477), 'code 3221225477, accès mémoire interdit');
  assert.equal(exitLabel(1), 'code 1');
  assert.equal(exitLabel(null), 'code null');
});

test('un conseil n’accompagne que les causes que le joueur peut corriger', () => {
  assert.match(exitAdvice(3489660927, []) ?? '', /attends sans cliquer/);
  assert.match(exitAdvice(1, [OUT_OF_MEMORY_SUMMARY]) ?? '', /baisse la mémoire allouée/);
  assert.equal(exitAdvice(1, ['Mixin apply failed']), null);
});
