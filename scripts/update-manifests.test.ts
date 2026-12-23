import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { writeManifests } from './update-manifests.ts';
import { manifestProblems } from './verify-manifests.ts';

const DATE = '2026-12-22T00:00:00.000Z';
const signedFor = (version: string): string =>
  Buffer.from(`untrusted comment: x\nabc\ntrusted comment: timestamp:1\tfile:a\tversion:${version}\ndef\n`).toString('base64');

function withBundles(changes: Readonly<Record<string, string | null>>, check: (dir: string) => void): void {
  const dir = mkdtempSync(join(tmpdir(), 'karamon-bundles-'));
  const files = {
    'Karamon Launcher_2.1.0_x64-setup.exe': 'windows',
    'Karamon Launcher_2.1.0_x64-setup.exe.sig': signedFor('2.1.0'),
    'Karamon Launcher_2.1.0_amd64.AppImage': 'linux',
    'Karamon Launcher_2.1.0_amd64.AppImage.sig': signedFor('2.1.0'),
    'Karamon Launcher_2.1.0_aarch64.dmg': 'mac arm',
    'Karamon Launcher_2.1.0_x64.dmg': 'mac intel',
    ...changes,
  };
  try {
    for (const [name, content] of Object.entries(files)) if (content !== null) writeFileSync(join(dir, name), content);
    check(dir);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

test('les deux générations du launcher trouvent la même version', () => {
  withBundles({}, (dir) => {
    writeManifests(dir, '2.1.0', DATE);

    assert.deepEqual(manifestProblems(dir), []);
    assert.deepEqual(
      readdirSync(dir)
        .filter((name) => name.startsWith('latest'))
        .sort(),
      ['latest-linux.yml', 'latest-mac.yml', 'latest.json', 'latest.yml'],
    );
    const { version, platforms } = JSON.parse(readFileSync(join(dir, 'latest.json'), 'utf8'));
    assert.equal(version, '2.1.0');
    assert.deepEqual(platforms['windows-x86_64'], {
      url: 'https://github.com/vskstudio/Karamon-launcher/releases/download/launcher-v2.1.0/Karamon-Launcher-Setup-2.1.0.exe',
      signature: signedFor('2.1.0'),
    });
    const sha512 = createHash('sha512').update('windows').digest('base64');
    assert.ok(readFileSync(join(dir, 'latest.yml'), 'utf8').includes(`sha512: ${sha512}\n    size: 7\n`));
  });
});

test('un installeur sans signature, ou signé pour une autre version, arrête tout avant d’écrire', () => {
  for (const signature of [null, signedFor('2.0.0')]) {
    withBundles({ 'Karamon Launcher_2.1.0_x64-setup.exe.sig': signature }, (dir) => {
      const before = readdirSync(dir);
      assert.throws(() => writeManifests(dir, '2.1.0', DATE), /n'est pas signé/);
      assert.deepEqual(readdirSync(dir), before);
    });
  }
});

test('un système manquant arrête tout', () => {
  withBundles({ 'Karamon Launcher_2.1.0_amd64.AppImage': null }, (dir) => {
    assert.throws(() => writeManifests(dir, '2.1.0', DATE), /linux-x86_64/);
  });
});
