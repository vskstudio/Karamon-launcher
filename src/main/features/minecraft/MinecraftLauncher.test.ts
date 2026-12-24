import assert from 'node:assert/strict';
import { test } from 'node:test';
import fs from 'node:fs';
import path from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import type { AppConfig } from '../../../ipc/contract.ts';
import { GameRunningError } from './InstanceSession.ts';
import { MinecraftLauncher } from './MinecraftLauncher.ts';
import { Config, ConfigNotReadYetError } from '../config/Config.ts';
import { applyFirstRunDefaults, sizeLegacyDefaultMemory } from '../config/FirstRunDefaults.ts';
import { lowEndReasons } from '../potato/PotatoSettings.ts';
import { GameInstance } from '../../shared/GameInstance.ts';
import { PackServer, jarOf, launcherHarness, publishPack, zipOf } from '../modpack/PackServer.fixture.ts';

const quiet = (): void => undefined;

test('synchroniser, réparer ou basculer un réglage pendant que le jeu tourne ne touche pas au dossier', async () => {
  const server = new PackServer();
  const jars = { 'demo-1.0.jar': jarOf('demo'), 'sodium-fabric-0.8.jar': jarOf('sodium') };
  publishPack(server, { jars });
  const h = launcherHarness(server);
  await h.sync();
  await h.play();
  server.files.set('mods.zip', zipOf({ ...jars, 'new-1.0.jar': jarOf('new') }));
  server.resetStats();

  await assert.rejects(h.launcher.syncOnly(h.config, quiet, quiet), GameRunningError);
  await assert.rejects(h.launcher.repair(h.config, quiet, quiet), GameRunningError);
  h.config.disableSodium = true;
  const toggled: string[] = [];
  await h.launcher.applyModToggles({ ...h.config, disableSodium: false }, h.config, (line) => toggled.push(line));
  assert.deepEqual(server.stats.heads, []);
  assert.ok(!fs.existsSync(path.join(h.game, 'mods', 'new-1.0.jar')));
  assert.ok(fs.existsSync(path.join(h.game, 'mods', 'sodium-fabric-0.8.jar')));
  assert.equal(toggled.length, 1);

  h.games[0].exit(0);
  assert.equal(h.launcher.isRunning(), false);
  await h.sync();
  assert.ok(fs.existsSync(path.join(h.game, 'mods', 'new-1.0.jar')));
  assert.ok(fs.existsSync(path.join(h.game, 'mods', 'sodium-fabric-0.8.jar.disabled')));
  h.cleanup();
});

test('synchroniser, réparer et jouer sur le même dossier passent l’un après l’autre', async () => {
  const server = new PackServer();
  publishPack(server, { jars: { 'big-1.0.jar': jarOf('big', 200) } });
  const h = launcherHarness(server);
  const speakers: string[] = [];
  const speaking = (name: string) => (): void => {
    if (speakers.at(-1) !== name) speakers.push(name);
  };
  const release = server.holdDownloads();

  const sync = h.launcher.syncOnly(h.config, speaking('sync'), quiet);
  const repair = h.launcher.repair(h.config, speaking('repair'), quiet);
  const play = h.play({ onStatus: speaking('play') });
  await sleep(30);
  release();
  await Promise.all([sync, repair, play]);

  assert.deepEqual(speakers, ['sync', 'repair', 'play']);
  h.games[0].exit(0);
  h.cleanup();
});

test('une deuxième demande de synchronisation pendant la première la rejoint au lieu d’en lancer une autre', async () => {
  const server = new PackServer();
  publishPack(server, { jars: { 'big-1.0.jar': jarOf('big', 50) } });
  const h = launcherHarness(server);
  const release = server.holdDownloads();
  const first = h.launcher.syncOnly(h.config, quiet, quiet);
  const second = h.launcher.syncOnly(h.config, quiet, quiet);
  await sleep(10);
  release();
  await Promise.all([first, second]);
  assert.deepEqual(
    server.stats.heads.filter((name) => name === 'mods.zip'),
    ['mods.zip'],
  );
  h.cleanup();
});

test('deux enregistrements rapprochés des bascules finissent sur l’état de la dernière config', async () => {
  const server = new PackServer();
  publishPack(server, { jars: { 'sodium-fabric-0.8.jar': jarOf('sodium'), 'voxy-0.2.jar': jarOf('voxy'), 'lib-1.jar': jarOf('lib') } });
  const h = launcherHarness(server);
  await h.sync();
  const c0 = { ...h.config };
  const c1: AppConfig = { ...c0, graphicsPreset: 'light', disableSodium: true };
  const c2: AppConfig = { ...c1, disableSodium: false };
  let saved = c1;
  const first = h.launcher.applyModToggles(c0, c1, quiet, () => saved);
  saved = c2;
  const second = h.launcher.applyModToggles(c1, c2, quiet, () => saved);
  await Promise.all([first, second]);

  const mods = fs.readdirSync(path.join(h.game, 'mods'));
  assert.ok(mods.includes('sodium-fabric-0.8.jar'));
  assert.ok(!mods.includes('sodium-fabric-0.8.jar.disabled'));
  assert.ok(mods.includes('voxy-0.2.jar.disabled'));
  h.cleanup();
});

test('une bascule des mods ne touche pas au dossier tant que la config n’a pas été lue', async () => {
  const server = new PackServer();
  publishPack(server, { jars: { 'sodium-fabric-0.8.jar': jarOf('sodium'), 'lib-1.jar': jarOf('lib') } });
  const h = launcherHarness(server);
  await h.sync();
  const before = { ...h.config };
  const after = { ...before, disableSodium: true };

  await assert.rejects(
    h.launcher.applyModToggles(before, after, quiet, () => {
      throw new ConfigNotReadYetError();
    }),
    ConfigNotReadYetError,
  );

  assert.ok(fs.existsSync(path.join(h.game, 'mods', 'sodium-fabric-0.8.jar')));
  h.cleanup();
});

const playedFabric = async (h: ReturnType<typeof launcherHarness>): Promise<string> => {
  await h.play();
  const game = h.games.at(-1)!;
  game.exit(0);
  return game.spec.fabricVersion;
};

test('le jeu démarre avec le Fabric du pack installé, à la montée comme au retour, sans toucher aux fichiers du joueur', async () => {
  const server = new PackServer();
  const h = launcherHarness(server);
  const own = { 'mods/perso-1.0.jar': 'mod', 'saves/monde/level.dat': 'monde', 'config/perso.json': 'réglage' };
  for (const [name, body] of Object.entries(own)) {
    fs.mkdirSync(path.dirname(path.join(h.game, name)), { recursive: true });
    fs.writeFileSync(path.join(h.game, name), body);
  }
  assert.equal(h.launcher.fabricVersion(h.game), '0.18.4');

  for (const [mod, loaderVersion] of [
    ['a', '0.18.4'],
    ['b', '0.19.5'],
    ['a', '0.18.4'],
  ]) {
    publishPack(server, { jars: { [`demo-${mod}.jar`]: jarOf(mod) }, loaderVersion });
    assert.equal(await playedFabric(h), loaderVersion);
    assert.equal(h.launcher.fabricVersion(h.game), loaderVersion);
  }
  server.files.set('pack.json', Buffer.from('{"loaderVersion":"0.19.5"}'));
  assert.equal(await playedFabric(h), '0.19.5');

  for (const [name, body] of Object.entries(own)) assert.equal(fs.readFileSync(path.join(h.game, name), 'utf8'), body);
  h.cleanup();
});

test('une version de Fabric absente, illisible ou piégée garde la dernière bonne, sinon celle du launcher', async () => {
  const server = new PackServer();
  const jars = { 'demo-1.0.jar': jarOf('demo') };
  const h = launcherHarness(server);
  const bad = ['{}', 'pas du json', 'null', '{"loaderVersion":"../../../x"}', '{"loaderVersion":19}'];
  publishPack(server, { jars });
  for (const body of bad) {
    server.files.set('pack.json', Buffer.from(body));
    assert.equal(await playedFabric(h), '0.18.4', body);
  }
  publishPack(server, { jars, loaderVersion: '0.19.5' });
  assert.equal(await playedFabric(h), '0.19.5');
  for (const body of bad) {
    server.files.set('pack.json', Buffer.from(body));
    assert.equal(await playedFabric(h), '0.19.5', body);
  }
  server.files.delete('pack.json');
  assert.equal(await playedFabric(h), '0.19.5');

  const state = path.join(h.game, path.basename(h.launcher.session(h.config).instance.syncState));
  fs.writeFileSync(state, fs.readFileSync(state, 'utf8').replace('"0.19.5"', '"../../x"'));
  assert.equal(h.launcher.fabricVersion(h.game), '0.18.4');
  h.cleanup();
});

test('hors ligne, un pack entier démarre avec son Fabric, un dossier vide ou une panne du serveur non', async () => {
  const server = new PackServer();
  const h = launcherHarness(server);
  server.offline = true;
  await assert.rejects(h.play(), /Impossible de joindre le serveur du pack/);

  server.offline = false;
  publishPack(server, { jars: { 'demo-1.0.jar': jarOf('demo') }, loaderVersion: '0.19.5' });
  await h.sync();
  server.offline = true;
  assert.equal(await playedFabric(h), '0.19.5');
  await assert.rejects(h.sync(), /Impossible de joindre le serveur du pack/);

  server.offline = false;
  server.files.delete('mods.zip');
  await assert.rejects(h.play(), /Impossible de joindre le serveur du pack/);
  h.cleanup();
});

test('sur un PC à puce AMD intégrée, un joueur de la 2.0.54 garde ses options, son shader, ses mods et sa mémoire', async () => {
  const machine = {
    totalMemMb: 16000,
    lowEndReasons: lowEndReasons({ totalMemMb: 16000, cpuCount: 12, gpus: [{ vendorId: 0x1002, deviceId: 0x1638 }] }),
  };
  assert.deepEqual(machine.lowEndReasons, ['carte graphique intégrée']);
  const server = new PackServer();
  publishPack(server, { jars: { 'demo-1.0.jar': jarOf('demo'), 'sodium-fabric-0.8.jar': jarOf('sodium') } });
  const h = launcherHarness(server);
  await h.sync();
  const chosen = {
    'options.txt':
      'renderDistance:16\nsimulationDistance:12\ngraphicsMode:1\nresourcePacks:["vanilla","file/Comforts.zip","file/Karamon UI"]\nincompatibleResourcePacks:[]\n',
    'config/iris.properties': 'shaderPack=MonShader.zip\nenableShaders=true\n',
    'config/sodium-options.json': '{"quality":{"weather_quality":"FANCY"}}',
    'mods/perso-1.0.jar': jarOf('perso').toString('latin1'),
  };
  for (const [name, body] of Object.entries(chosen)) {
    fs.mkdirSync(path.dirname(path.join(h.game, name)), { recursive: true });
    fs.writeFileSync(path.join(h.game, name), body, 'latin1');
  }
  const file = path.join(h.root, 'config.json');
  const saved = { graphicsPreset: 'full', memoryMb: 10240, potatoHintDismissed: true, memorySizedToMachine: true };
  fs.writeFileSync(file, JSON.stringify({ ...saved, mcGameDir: h.game }));

  const config = new Config(file, quiet).load();
  applyFirstRunDefaults(config, new GameInstance(h.game), machine, quiet);
  sizeLegacyDefaultMemory(config, machine, quiet);
  Object.assign(h.config, config.get());
  await h.play();

  assert.equal(h.games[0].spec.memoryMb, 10240);
  for (const [name, body] of Object.entries(chosen)) {
    assert.equal(fs.readFileSync(path.join(h.game, name), 'latin1'), body, name);
  }
  h.games[0].exit(0);
  h.cleanup();
});

test('les modèles se chargent à la demande jusqu’à 6 Go de mémoire, et l’option du joueur passe après', () => {
  const flag = '-Dmodernfix.config.mixin.perf.dynamic_resources=true';
  const own = '-Dmodernfix.config.mixin.perf.dynamic_resources=false';
  const config = { ...launcherHarness(new PackServer()).config, graphicsPreset: 'full' as const, jvmArgs: '' };
  assert.equal(MinecraftLauncher.jvmSettings({ ...config, memoryMb: 6144 }, 32768, '0.19.5').jvmArgs, flag);
  assert.equal(MinecraftLauncher.jvmSettings({ ...config, memoryMb: 6656 }, 32768, '0.19.5').jvmArgs, '');
  assert.equal(MinecraftLauncher.jvmSettings({ ...config, memoryMb: 4096, jvmArgs: own }, 32768, '0.19.5').jvmArgs, `${flag} ${own}`);
  const light = MinecraftLauncher.jvmSettings({ ...config, graphicsPreset: 'light', memoryMb: 12288 }, 7900, '0.19.5');
  assert.equal(light.memoryMb, 4096);
  assert.ok(light.jvmArgs.endsWith(flag));
  assert.equal(MinecraftLauncher.jvmSettings({ ...config, memoryMb: 4096 }, 32768, '0.18.4').jvmArgs, '');
});
