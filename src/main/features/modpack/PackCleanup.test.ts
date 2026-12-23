import assert from 'node:assert/strict';
import { test } from 'node:test';
import fs from 'node:fs';
import path from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';
import AdmZip from 'adm-zip';
import { PackServer, jarOf, launcherHarness, publishPack } from './PackServer.fixture.ts';

function names(...parts: string[]): string[] {
  return fs.readdirSync(path.join(...parts)).sort();
}

function dropFromPack(server: PackServer, group: 'resourcepacks' | 'shaderpacks', dropped: string): void {
  const assets = new AdmZip(server.files.get('assets.zip'));
  const manifest = JSON.parse(assets.getEntry(`${group}-manifest.json`)!.getData().toString()) as { name: string }[];
  assets.deleteFile(`${group}/${dropped}`);
  assets.updateFile(`${group}-manifest.json`, Buffer.from(JSON.stringify(manifest.filter((entry) => entry.name !== dropped))));
  server.files.set('assets.zip', assets.toBuffer());
}

function corruptInArchive(server: PackServer, archive: string, entry: string): void {
  const body = Buffer.from(server.files.get(archive)!);
  const inData = body.indexOf(entry) + entry.length + 60;
  body[inData] ^= 0xff;
  server.files.set(archive, body);
}

async function whileLocked(isLocked: (file: string) => boolean, run: () => Promise<void>): Promise<void> {
  const unlinkSync = fs.unlinkSync;
  fs.unlinkSync = (file) => {
    if (isLocked(String(file))) throw new Error('EBUSY: resource busy or locked');
    unlinkSync(file);
  };
  try {
    await run();
  } finally {
    fs.unlinkSync = unlinkSync;
  }
}

test('un joueur en retard de plusieurs versions ne garde que la dernière, avec ses propres fichiers', async () => {
  const server = new PackServer();
  publishPack(server, { jars: { 'a-1.jar': jarOf('a', 20), 'b-1.jar': jarOf('b', 20), 'c2me-1.jar': jarOf('c2me', 20) } });
  const h = launcherHarness(server, { disabledJarPrefixes: ['c2me'] });
  await h.sync();
  const mine = ['mods/minimap.jar', 'resourcepacks/Mien.zip', 'saves/Monde/level.dat', 'screenshots/a.png', 'config/minimap.json'];
  for (const file of mine) {
    fs.mkdirSync(path.dirname(path.join(h.game, file)), { recursive: true });
    fs.writeFileSync(path.join(h.game, file), 'au joueur');
  }

  for (const version of [2, 3, 4]) {
    publishPack(server, {
      jars: { [`a-${version}.jar`]: jarOf('a', 20), [`c2me-${version}.jar`]: jarOf('c2me', 20), 'b-1.jar': jarOf('b', 20) },
    });
    if (version === 3) continue;
    const lines = await h.sync();
    assert.ok(lines.includes('Mod ajouté conservé: minimap.jar'));
  }

  assert.deepEqual(names(h.game, 'mods'), ['a-4.jar', 'b-1.jar', 'minimap.jar', 'mods-disabled']);
  assert.deepEqual(names(h.game, 'mods', 'mods-disabled'), ['c2me-4.jar']);
  for (const file of mine) assert.equal(fs.readFileSync(path.join(h.game, file), 'utf8'), 'au joueur');
  h.cleanup();
});

test('une mise à jour interrompue garde l’ancienne version, et ses restes partent avec la version suivante', async () => {
  const server = new PackServer();
  publishPack(server, { jars: { 'a-1.jar': jarOf('a', 20) } });
  const h = launcherHarness(server);
  await h.sync();

  publishPack(server, { jars: { 'a-2.jar': jarOf('a', 200), 'z-2.jar': jarOf('z', 1) } });
  corruptInArchive(server, 'mods.zip', 'z-2.jar');
  await assert.rejects(h.sync());
  const deadline = Date.now() + 5000;
  while (!fs.existsSync(path.join(h.game, 'mods', 'a-2.jar')) && Date.now() < deadline) await delay(5);
  assert.deepEqual(names(h.game, 'mods'), ['a-1.jar', 'a-2.jar']);
  fs.rmSync(path.join(h.game, '.karamon-integrity-cache.json'));

  publishPack(server, { jars: { 'a-3.jar': jarOf('a', 20) } });
  await h.sync();
  assert.deepEqual(names(h.game, 'mods'), ['a-3.jar']);
  h.cleanup();
});

test('un fichier verrouillé ne bloque pas la mise à jour et part à la synchronisation suivante', async () => {
  const server = new PackServer();
  publishPack(server, { jars: { 'a-1.jar': jarOf('a', 20) } });
  const h = launcherHarness(server);
  await h.sync();
  publishPack(server, { jars: { 'a-2.jar': jarOf('a', 20) } });

  await whileLocked(
    (file) => file.endsWith('a-1.jar'),
    async () => {
      for (let attempt = 0; attempt < 2; attempt++) {
        const lines = await h.sync();
        assert.ok(lines.some((line) => line.startsWith('Nettoyage reporté') && line.includes('mods/a-1.jar')));
      }
    },
  );
  assert.deepEqual(names(h.game, 'mods'), ['a-1.jar', 'a-2.jar']);

  server.resetStats();
  await h.sync();
  assert.deepEqual(names(h.game, 'mods'), ['a-2.jar']);
  assert.equal(server.stats.bytes, 0);
  h.cleanup();
});

test('ne supprime rien à travers un lien vers l’extérieur, mais suit un dossier de jeu lui-même déplacé', async () => {
  const server = new PackServer();
  publishPack(server, { jars: { 'a-1.jar': jarOf('a', 20) } });
  const h = launcherHarness(server);
  const moved = path.join(h.root, 'autre-disque');
  fs.mkdirSync(moved);
  fs.symlinkSync(moved, h.game, 'junction');
  await h.sync();
  const outside = path.join(h.root, 'ailleurs');
  fs.renameSync(path.join(moved, 'resourcepacks'), outside);
  fs.symlinkSync(outside, path.join(moved, 'resourcepacks'), 'junction');
  fs.writeFileSync(path.join(outside, '.karamon-extract-12-34-UI.zip'), 'reste');

  publishPack(server, { jars: { 'a-2.jar': jarOf('a', 20) } });
  dropFromPack(server, 'resourcepacks', 'Comforts.zip');
  dropFromPack(server, 'resourcepacks', 'Karamon UI.zip');
  const lines = await h.sync();

  assert.deepEqual(names(moved, 'mods'), ['a-2.jar']);
  assert.deepEqual(names(outside), ['.karamon-extract-12-34-UI.zip', 'Comforts.zip', 'Karamon UI']);
  assert.ok(lines.some((line) => line.includes('hors de Karamon')));
  h.cleanup();
});

test('un fichier du pack remplacé par un lien reste en place, sa cible aussi', async () => {
  const server = new PackServer();
  publishPack(server, { jars: { 'a-1.jar': jarOf('a', 20) } });
  const h = launcherHarness(server);
  await h.sync();
  const precious = path.join(h.root, 'precieux');
  fs.mkdirSync(precious);
  fs.writeFileSync(path.join(precious, 'monde.dat'), 'monde');
  const ui = path.join(h.game, 'resourcepacks', 'Karamon UI');
  fs.rmSync(ui, { recursive: true });
  fs.symlinkSync(precious, ui, 'junction');

  dropFromPack(server, 'resourcepacks', 'Karamon UI.zip');
  await h.sync();

  assert.ok(fs.lstatSync(ui).isSymbolicLink());
  assert.deepEqual(names(precious), ['monde.dat']);
  h.cleanup();
});

test('un mod ajouté en double d’un mod du pack est mis de côté, jamais supprimé', async () => {
  const server = new PackServer();
  publishPack(server, { jars: { 'a-1.jar': jarOf('a', 20) } });
  const h = launcherHarness(server);
  await h.sync();
  const mine = jarOf('a', 5);
  fs.writeFileSync(path.join(h.game, 'mods', 'mon-a.jar'), mine);

  publishPack(server, { jars: { 'a-2.jar': jarOf('a', 20) } });
  await h.sync();

  assert.deepEqual(names(h.game, 'mods'), ['a-2.jar', 'mon-a.jar.disabled']);
  assert.ok(fs.readFileSync(path.join(h.game, 'mods', 'mon-a.jar.disabled')).equals(mine));
  h.cleanup();
});

test('sans version complète vérifiée, rien n’est supprimé ; le nettoyage se fait une fois le pack réparé', async () => {
  const server = new PackServer();
  publishPack(server, { jars: { 'a-1.jar': jarOf('a', 20), 'b-1.jar': jarOf('b', 20) } });
  const h = launcherHarness(server);
  await h.sync();

  publishPack(server, { jars: { 'a-2.jar': jarOf('a', 20), 'b-1.jar': jarOf('b', 20) } });
  const lines = await h.sync((line) => {
    if (line === '+ a-2.jar') fs.rmSync(path.join(h.game, 'mods', 'a-2.jar'));
  });
  assert.ok(lines.some((line) => line.startsWith('Pack incomplet')));
  assert.deepEqual(names(h.game, 'mods'), ['a-1.jar.disabled', 'b-1.jar']);

  await h.sync();
  assert.deepEqual(names(h.game, 'mods'), ['a-2.jar', 'b-1.jar']);
  h.cleanup();
});

test('avec un état de synchronisation perdu, seuls les jars que le launcher a écrits sont supprimés', async () => {
  const server = new PackServer();
  publishPack(server, { jars: { 'a-1.jar': jarOf('a', 20), 'vieux-1.jar': jarOf('vieux', 20) } });
  const h = launcherHarness(server);
  await h.sync();
  fs.rmSync(path.join(h.game, '.karamon-sync-cache.json'));
  fs.writeFileSync(path.join(h.game, 'mods', 'inconnu.jar'), jarOf('inconnu', 5));

  publishPack(server, { jars: { 'a-2.jar': jarOf('a', 20) } });
  await h.sync();

  assert.deepEqual(names(h.game, 'mods'), ['a-2.jar', 'inconnu.jar']);
  h.cleanup();
});

test('garde les réglages de shader modifiés par le joueur quand le pack abandonne le shader', async () => {
  const server = new PackServer();
  publishPack(server, { jars: { 'a-1.jar': jarOf('a', 20) } });
  const h = launcherHarness(server);
  await h.sync();
  fs.writeFileSync(path.join(h.game, 'shaderpacks', 'KARAMON - Shader.txt'), 'mes réglages');

  dropFromPack(server, 'shaderpacks', 'KARAMON - Shader.txt');
  dropFromPack(server, 'shaderpacks', 'KARAMON - Shader.zip');
  await h.sync();

  assert.deepEqual(names(h.game, 'shaderpacks'), ['KARAMON - Shader.txt']);
  h.cleanup();
});

test('un état qui désigne un dossier entier ou un chemin extérieur ne supprime rien', async () => {
  const server = new PackServer();
  publishPack(server, { jars: { 'a-1.jar': jarOf('a', 20) } });
  const h = launcherHarness(server);
  await h.sync();
  fs.writeFileSync(path.join(h.root, 'dehors.txt'), 'dehors');
  const file = path.join(h.game, '.karamon-sync-cache.json');
  const stale = [
    'resourcepacks/',
    'resourcepacks//',
    'resourcepacks/./',
    'mods/../../dehors.txt',
    '../dehors.txt',
    'saves/',
    'options.txt',
  ];
  fs.mkdirSync(path.join(h.game, 'saves'));
  fs.writeFileSync(file, JSON.stringify({ ...JSON.parse(fs.readFileSync(file, 'utf8')), stale }));

  await h.sync();

  assert.ok(fs.existsSync(path.join(h.root, 'dehors.txt')));
  assert.ok(fs.existsSync(path.join(h.game, 'saves')));
  assert.ok(fs.existsSync(path.join(h.game, 'options.txt')));
  assert.deepEqual(names(h.game, 'resourcepacks'), ['Comforts.zip', 'Karamon UI']);
  h.cleanup();
});

test('les fichiers temporaires des anciennes versions du launcher partent même si le pack est à jour', async () => {
  const server = new PackServer();
  publishPack(server, { jars: { 'a-1.jar': jarOf('a', 20) } });
  const h = launcherHarness(server);
  await h.sync();
  const leftovers = [
    '.karamon-mods.zip',
    '.karamon-assets.zip.tmp',
    '.karamon-delta-4242-a-1.jar',
    'resourcepacks/.karamon-extract-4242-1700000000000-Karamon UI.zip',
    'mods/.a-1.jar.999999999-7.karamon-tmp',
    '.karamon-assets/mods/a.jar',
  ];
  for (const file of leftovers) {
    fs.mkdirSync(path.dirname(path.join(h.game, file)), { recursive: true });
    fs.writeFileSync(path.join(h.game, file), 'reste');
  }

  server.resetStats();
  await h.sync();

  assert.equal(server.stats.bytes, 0);
  assert.deepEqual(
    [...leftovers, '.karamon-assets'].filter((file) => fs.existsSync(path.join(h.game, file))),
    [],
  );
  assert.ok(fs.existsSync(path.join(h.game, '.karamon-overrides.zip')));
  h.cleanup();
});

test('un ancien mod que le joueur remet lui-même n’est pas supprimé au lancement suivant', async () => {
  const server = new PackServer();
  const old = jarOf('vieux', 20);
  publishPack(server, { jars: { 'a-1.jar': jarOf('a', 20), 'vieux-1.jar': old } });
  const h = launcherHarness(server);
  await h.sync();
  const jar = path.join(h.game, 'mods', 'vieux-1.jar');
  const { atime, mtime } = fs.statSync(jar);

  publishPack(server, { jars: { 'a-1.jar': jarOf('a', 20) } });
  await h.sync();
  assert.deepEqual(names(h.game, 'mods'), ['a-1.jar']);
  fs.writeFileSync(jar, old);
  fs.utimesSync(jar, atime, mtime);

  await h.sync();
  await h.sync();

  assert.deepEqual(names(h.game, 'mods'), ['a-1.jar', 'vieux-1.jar']);
  h.cleanup();
});
