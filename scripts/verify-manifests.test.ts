import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { manifestProblems, updaterProblems } from './verify-manifests.ts';

function withArtifacts(files: Record<string, string>, check: (dir: string) => void): void {
  const dir = mkdtempSync(join(tmpdir(), 'karamon-manifests-'));
  try {
    for (const [name, content] of Object.entries(files)) writeFileSync(join(dir, name), content);
    check(dir);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

const windowsManifest = (file: string) =>
  `version: 2.0.15\nfiles:\n  - url: ${file}\n    sha512: abc\n    size: 1\npath: ${file}\nsha512: abc\n`;

test('a manifest whose files are all published passes', () => {
  withArtifacts(
    {
      'latest.yml': windowsManifest('Karamon-Launcher-Setup-2.0.15.exe'),
      'Karamon-Launcher-Setup-2.0.15.exe': 'x',
    },
    (dir) => assert.deepEqual(manifestProblems(dir), []),
  );
});

test('a manifest pointing at a file missing from the artifacts fails', () => {
  withArtifacts(
    {
      'latest.yml': windowsManifest('Karamon-Launcher-Setup-2.0.15.exe'),
      'Karamon-Launcher-Setup-2.0.14.exe': 'x',
    },
    (dir) => assert.equal(manifestProblems(dir).length, 2),
  );
});

test('a file name with a space fails even when the manifest matches it', () => {
  withArtifacts(
    {
      'latest.yml': windowsManifest("'Karamon Launcher Setup 2.0.15.exe'"),
      'Karamon Launcher Setup 2.0.15.exe': 'x',
    },
    (dir) => assert.equal(manifestProblems(dir).length, 3),
  );
});

test('artifacts without any manifest fail', () => {
  withArtifacts({ 'Karamon-Launcher-2.0.15.AppImage': 'x' }, (dir) => {
    assert.deepEqual(manifestProblems(dir), [`Aucun manifeste latest*.yml dans ${dir}.`]);
  });
});

const PUBLIC_KEY =
  'dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEEzNzc1REU5NzYyOEZBMzgKUldRNCtpaDI2VjEzbzlncE53bjdod2E0ZHYzNUJQNUhQTk5mSi8wS21WbVdwV2tJNXZTemRyeUIK';
const SIGNATURE_OF_BONJOUR =
  'dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVRNCtpaDI2VjEzbzRkS3VobTJqRE9UcnFTN1dRZFZEQVJPdSt4NDNwcmR1QXFWdnF4QW1TdU1LT1RrMkI3dTN2VFBaVm9oNjBoemFjbElqZm9jQ05UOS93cE9yb3ltNHdnPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk4MDM5MzkxCWZpbGU6Zi5iaW4JdmVyc2lvbjozLjAuMAplZWZTckdyZEM4MlZHWHUvNzlwSExzVXdqZEs2WmhrYmRxL1lVV2F3TzBKdlhsM0pPRytocG5VMWlIdmQrUERadXZ6MXhYSzVHU0Q3eW1PYzlnL1ZEQT09Cg==';

const updaterManifest = (signature: string) => {
  const update = { url: 'https://exemple.test/launcher-v3.0.0/essai.exe', signature };
  return JSON.stringify({ version: '3.0.0', platforms: { 'windows-x86_64': update, 'linux-x86_64': update } });
};

test('an update signed by the expected key passes', () => {
  withArtifacts({ 'latest.json': updaterManifest(SIGNATURE_OF_BONJOUR), 'essai.exe': 'bonjour' }, (dir) =>
    assert.deepEqual(updaterProblems(dir, PUBLIC_KEY), []),
  );
});

test('an altered, unsigned, missing or foreign update is refused on every system', () => {
  const otherKey = Buffer.from(PUBLIC_KEY, 'base64').toString('utf8').split('\n');
  const foreign = Buffer.from(otherKey[1] ?? '', 'base64');
  foreign[41] = (foreign[41] ?? 0) ^ 1;
  const foreignKey = Buffer.from(`${otherKey[0]}\n${foreign.toString('base64')}\n`).toString('base64');
  const refused: [Record<string, string>, string][] = [
    [{ 'latest.json': updaterManifest(SIGNATURE_OF_BONJOUR), 'essai.exe': 'bonsoir' }, PUBLIC_KEY],
    [{ 'latest.json': updaterManifest(''), 'essai.exe': 'bonjour' }, PUBLIC_KEY],
    [{ 'latest.json': updaterManifest(SIGNATURE_OF_BONJOUR) }, PUBLIC_KEY],
    [{ 'latest.json': updaterManifest(SIGNATURE_OF_BONJOUR), 'essai.exe': 'bonjour' }, foreignKey],
  ];
  for (const [files, key] of refused) withArtifacts(files, (dir) => assert.equal(updaterProblems(dir, key).length, 2));
});
