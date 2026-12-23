import { afterEach, beforeEach, describe, expect, test } from 'bun:test';
import fs from 'fs';
import os from 'os';
import path from 'path';
import type { GameInstance } from '../../shared/GameInstance.ts';
import { parseScreenshotUrl, screenshotUrl } from './ScreenshotAddress.ts';
import { Screenshots } from './Screenshots.ts';

let root: string;
let instance: GameInstance;
const screenshots = new Screenshots();

beforeEach(() => {
  root = fs.mkdtempSync(path.join(os.tmpdir(), 'karamon-shots-'));
  instance = { screenshotsDir: path.join(root, 'screenshots') } as GameInstance;
  fs.mkdirSync(instance.screenshotsDir);
});

afterEach(() => fs.rmSync(root, { recursive: true, force: true }));

function shoot(name: string, takenAt = new Date()): string {
  const file = path.join(instance.screenshotsDir, name);
  fs.writeFileSync(file, 'image');
  fs.utimesSync(file, takenAt, takenAt);
  return file;
}

describe('ScreenshotAddress', () => {
  test.each(['2026-12-01_10.00.00.png', 'Île 100% à moi #1?.png', "l'arène & co.webp"])(
    'retrouve %s dans une adresse que Chromium accepte',
    (name) => {
      const url = screenshotUrl({ rendition: 'thumbnail', name });
      expect(new URL(url.replace('karamon-shot:', 'https:')).host).toBe('thumbnail');
      expect(parseScreenshotUrl(url)).toEqual({ rendition: 'thumbnail', name });
    },
  );

  test('refuse une adresse inconnue', () => {
    expect(parseScreenshotUrl('karamon-shot://ailleurs/a.png')).toBeNull();
    expect(parseScreenshotUrl('karamon-shot://original/%E0%A4%A')).toBeNull();
  });
});

describe('Screenshots', () => {
  test('range les captures de la plus récente à la plus ancienne et ignore le reste', () => {
    shoot('ancienne.png', new Date('2026-12-01'));
    shoot('recente.JPG', new Date('2026-12-02'));
    shoot('notes.txt');
    fs.mkdirSync(path.join(instance.screenshotsDir, 'dossier.png'));
    expect(screenshots.list(instance).screenshots.map((shot) => shot.name)).toEqual(['recente.JPG', 'ancienne.png']);
  });

  test('ne sert que les images du dossier de captures', () => {
    const file = shoot('a.png');
    fs.writeFileSync(path.join(root, 'secret.png'), 'secret');
    fs.symlinkSync(path.join(root, 'secret.png'), path.join(instance.screenshotsDir, 'lien.png'));
    shoot('notes.txt');
    expect(screenshots.imageFile(instance, 'a.png')).toBe(file);
    for (const name of ['../secret.png', path.join(root, 'secret.png'), 'lien.png', 'notes.txt', 'absente.png']) {
      expect(() => screenshots.imageFile(instance, name)).toThrow();
    }
  });
});
