import assert from 'node:assert/strict';
import { test } from 'node:test';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { writeFileAtomic } from './AtomicWrite.ts';

function tmpDir(): string {
  return fs.mkdtempSync(path.join(os.tmpdir(), 'atomic-write-'));
}

test('remplace le contenu sans laisser de fichier temporaire', () => {
  const dir = tmpDir();
  const target = path.join(dir, 'config', 'mod.json');
  writeFileAtomic(target, '{"a":1}');
  writeFileAtomic(target, Buffer.from('{"a":2}'));
  assert.equal(fs.readFileSync(target, 'utf8'), '{"a":2}');
  assert.deepEqual(fs.readdirSync(path.dirname(target)), ['mod.json']);
  fs.rmSync(dir, { recursive: true, force: true });
});

test('un fichier remplacé par un lien garde son lien, et c’est la cible qui est écrite', { skip: process.platform === 'win32' }, () => {
  const dir = tmpDir();
  const shared = path.join(dir, 'partage.txt');
  const link = path.join(dir, 'options.txt');
  fs.writeFileSync(shared, 'avant');
  fs.symlinkSync(shared, link);
  writeFileAtomic(link, 'après');
  assert.ok(fs.lstatSync(link).isSymbolicLink());
  assert.equal(fs.readFileSync(shared, 'utf8'), 'après');
  fs.rmSync(dir, { recursive: true, force: true });
});
