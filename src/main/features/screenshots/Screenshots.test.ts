import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, test } from 'node:test';
import { GameInstance } from '../../shared/GameInstance.ts';
import { parseScreenshotUrl, screenshotUrl } from './ScreenshotAddress.ts';
import { Screenshots } from './Screenshots.ts';

let root: string;
let instance: GameInstance;
const screenshots = new Screenshots();

beforeEach(() => {
  root = fs.mkdtempSync(path.join(os.tmpdir(), 'karamon-shots-'));
  instance = new GameInstance(root);
  fs.mkdirSync(instance.screenshotsDir);
});

afterEach(() => fs.rmSync(root, { recursive: true, force: true }));

function shoot(name: string, takenAt = new Date()): string {
  const file = path.join(instance.screenshotsDir, name);
  fs.writeFileSync(file, 'image');
  fs.utimesSync(file, takenAt, takenAt);
  return file;
}

function refusesToServe(name: string): void {
  assert.throws(() => screenshots.imageFile(instance, name), name);
}

for (const name of ['2026-12-01_10.00.00.png', 'Île 100% à moi #1?.png', "l'arène & co.webp"]) {
  test(`une capture nommée ${name} se retrouve dans une adresse que Chromium accepte`, () => {
    const url = screenshotUrl({ rendition: 'thumbnail', name });
    assert.equal(new URL(url.replace('karamon-shot:', 'https:')).host, 'thumbnail');
    assert.deepEqual(parseScreenshotUrl(url), { rendition: 'thumbnail', name });
  });
}

test('une adresse de capture inconnue est refusée', () => {
  assert.equal(parseScreenshotUrl('karamon-shot://ailleurs/a.png'), null);
  assert.equal(parseScreenshotUrl('karamon-shot://original/%E0%A4%A'), null);
});

test('les captures vont de la plus récente à la plus ancienne, sans le reste du dossier', () => {
  shoot('ancienne.png', new Date('2026-12-01'));
  shoot('recente.JPG', new Date('2026-12-02'));
  shoot('notes.txt');
  fs.mkdirSync(path.join(instance.screenshotsDir, 'dossier.png'));
  assert.deepEqual(
    screenshots.list(instance).screenshots.map((shot) => shot.name),
    ['recente.JPG', 'ancienne.png'],
  );
});

test('seules les images du dossier de captures sont servies', () => {
  const file = shoot('a.png');
  fs.writeFileSync(path.join(root, 'secret.png'), 'secret');
  fs.symlinkSync(path.join(root, 'secret.png'), path.join(instance.screenshotsDir, 'lien.png'));
  shoot('notes.txt');
  assert.equal(screenshots.imageFile(instance, 'a.png'), file);
  refusesToServe('../secret.png');
  refusesToServe(path.join(root, 'secret.png'));
  refusesToServe('lien.png');
  refusesToServe('notes.txt');
  refusesToServe('absente.png');
});
