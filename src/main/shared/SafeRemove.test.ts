import assert from 'node:assert/strict';
import { test } from 'node:test';
import fs from 'fs';
import path from 'path';
import { removeInside } from './SafeRemove.ts';
import { makeTempDir } from './TempDir.fixture.ts';

test('un lien vers un dossier extérieur est reconnu même avec un « / » final', () => {
  const dir = makeTempDir('safe-remove-');
  const outside = path.join(dir, 'dehors');
  const root = path.join(dir, 'jeu');
  fs.mkdirSync(path.join(outside, 'monde'), { recursive: true });
  fs.mkdirSync(root);
  fs.symlinkSync(outside, path.join(root, 'pack'), 'junction');

  assert.deepEqual(removeInside(root, `${path.join(root, 'pack')}/`, 'folder'), { kind: 'foreign', reason: 'lien symbolique' });

  assert.ok(fs.existsSync(path.join(outside, 'monde')));
  fs.rmSync(dir, { recursive: true, force: true });
});
