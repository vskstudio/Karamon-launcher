import assert from 'node:assert/strict';
import { test } from 'node:test';
import fs from 'node:fs';
import path from 'node:path';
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

test('un lien rangé dans un dossier supprimé est retiré sans toucher à ce qu’il vise', () => {
  const dir = makeTempDir('safe-remove-');
  const outside = path.join(dir, 'dehors');
  const root = path.join(dir, 'jeu');
  const pack = path.join(root, 'pack');
  const save = path.join(outside, 'monde', 'level.dat');
  fs.mkdirSync(path.dirname(save), { recursive: true });
  fs.writeFileSync(save, 'monde');
  fs.mkdirSync(path.join(pack, 'assets'), { recursive: true });
  fs.symlinkSync(outside, path.join(pack, 'assets', 'lien'), 'junction');

  assert.deepEqual(removeInside(root, pack, 'folder'), { kind: 'removed' });

  assert.ok(!fs.existsSync(pack));
  assert.equal(fs.readFileSync(save, 'utf8'), 'monde');
  fs.rmSync(dir, { recursive: true, force: true });
});

test('un fichier en lecture seule est supprimé, seul ou dans un dossier', () => {
  const root = makeTempDir('safe-remove-');
  const alone = path.join(root, 'mod.jar');
  const pack = path.join(root, 'pack');
  fs.mkdirSync(pack);
  for (const file of [alone, path.join(pack, 'pack.mcmeta')]) {
    fs.writeFileSync(file, 'ancien');
    fs.chmodSync(file, 0o444);
  }

  assert.deepEqual(removeInside(root, alone), { kind: 'removed' });
  assert.deepEqual(removeInside(root, pack, 'folder'), { kind: 'removed' });

  assert.deepEqual(fs.readdirSync(root), []);
});
