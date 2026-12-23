import assert from 'node:assert/strict';
import { test } from 'node:test';
import fs from 'node:fs';
import path from 'node:path';
import { Paths } from '../../shared/Paths.ts';
import { makeTempDir } from '../../shared/TempDir.fixture.ts';
import { removeUnusedGameFiles, type NeededGameFiles } from './GameFilesCleanup.ts';

const OLD_HASH = `aa${'0'.repeat(38)}`;
const HASH = `aa${'1'.repeat(38)}`;

function install(files: string[]): { root: string; paths: Paths; left: () => string[] } {
  const root = makeTempDir('karamon-game-files-');
  for (const file of files) {
    fs.mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
    fs.writeFileSync(path.join(root, file), 'x');
  }
  return { root, paths: new Paths(root), left: () => files.filter((file) => fs.existsSync(path.join(root, file))) };
}

function needed(paths: Paths): NeededGameFiles {
  return {
    versions: ['fabric-loader-0.19.5-1.21.1', '1.21.1'],
    libraries: [path.join(paths.librariesDir, 'net/fabricmc/fabric-loader/0.19.5/fabric-loader-0.19.5.jar')],
    assets: { index: '17', hashes: [HASH] },
  };
}

test('retire l’ancienne version de Fabric et de Minecraft et garde tout le reste', () => {
  const current = [
    'versions/fabric-loader-0.19.5-1.21.1/fabric-loader-0.19.5-1.21.1.json',
    'versions/1.21.1/1.21.1.jar',
    'libraries/net/fabricmc/fabric-loader/0.19.5/fabric-loader-0.19.5.jar',
    `assets/objects/aa/${HASH}`,
    'assets/indexes/17.json',
    'assets/skins/ab/peau',
  ];
  const others = [
    'versions/MonProfil/MonProfil.json',
    'libraries/notes.txt',
    'instances/Karamon/saves/Monde/level.dat',
    'instances/Karamon/mods/a.jar',
    'backups/karamon-2026-12-01T10-00-00.zip',
    'accounts.json',
  ];
  const unused = [
    'versions/fabric-loader-0.18.4-1.21.1/fabric-loader-0.18.4-1.21.1.json',
    'versions/1.20.1/1.20.1.jar',
    'libraries/net/fabricmc/fabric-loader/0.18.4/fabric-loader-0.18.4.jar',
    'libraries/org/ow2/asm/asm/9.9/asm-9.9.jar.tmp',
    `assets/objects/aa/${OLD_HASH}`,
    'assets/indexes/12.json',
    'cache/OpenJDK21U-jre_x64_windows_hotspot_21.0.5_11.zip',
    'backups/.karamon-2026-12-01T10-00-00.zip.999999999-3.karamon-tmp',
  ];
  const { paths, left } = install([...current, ...others, ...unused]);
  const lines: string[] = [];

  removeUnusedGameFiles(paths, needed(paths), (line) => lines.push(line));

  assert.deepEqual(left(), [...current, ...others]);
  assert.equal(lines.length, 1);
});

test('un dossier redirigé ailleurs n’est jamais nettoyé et le lancement continue', () => {
  const old = 'versions/1.20.1/1.20.1.jar';
  const { root, paths } = install([old]);
  const outside = makeTempDir('karamon-partage-');
  fs.renameSync(paths.versionsDir, path.join(outside, 'versions'));
  fs.symlinkSync(path.join(outside, 'versions'), path.join(root, 'versions'), 'junction');
  const lines: string[] = [];

  removeUnusedGameFiles(paths, needed(paths), (line) => lines.push(line));

  assert.ok(fs.existsSync(path.join(outside, old)));
  assert.match(lines.join('\n'), /Nettoyage reporté/);
});
