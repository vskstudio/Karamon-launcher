import assert from 'node:assert/strict';
import { test } from 'node:test';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import AdmZip from 'adm-zip';
import { POTATO_MODS } from './PotatoMods.ts';
import { toggledModFor } from '../modtoggles/ModToggles.ts';
import { GameInstance } from '../../shared/GameInstance.ts';
import { reconcilePlayerToggles } from '../minecraft/PlayerToggles.ts';
import type { GraphicsPreset } from '../../../shared/GraphicsPreset.ts';
import { cannotMakeFilesInaccessible, makeAccessible, makeInaccessible } from '../../shared/Inaccessible.fixture.ts';

const potatoModFor = (fileName: string) => toggledModFor(POTATO_MODS, fileName);

function jar(id: string): Buffer {
  const zip = new AdmZip();
  zip.addFile('fabric.mod.json', Buffer.from(JSON.stringify({ id, environment: 'client' })));
  return zip.toBuffer();
}

function gameDir(jars: Record<string, Buffer>): GameInstance {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'karamon-potato-'));
  fs.mkdirSync(path.join(dir, 'mods'), { recursive: true });
  fs.mkdirSync(path.join(dir, 'config'), { recursive: true });
  for (const [name, data] of Object.entries(jars)) fs.writeFileSync(path.join(dir, 'mods', name), data);
  return new GameInstance(dir);
}

function graphics(
  instance: GameInstance,
  preset: GraphicsPreset,
  packJars: string[] | null,
  trigger: 'graphics' | 'sodium' = 'graphics',
): string[] {
  const lines: string[] = [];
  reconcilePlayerToggles(instance, { graphicsPreset: preset, disableSodium: false }, packJars && new Set(packJars), trigger, (l) =>
    lines.push(l),
  );
  return lines;
}

function potato(instance: GameInstance, on: boolean, packJars: string[] | null): string[] {
  return graphics(instance, on ? 'light' : 'full', packJars);
}

const OPTIONS = 'renderDistance:12\nao:true\nresourcePacks:["vanilla"]\n';
const IRIS = '#Iris\nenableShaders=true\nshaderPack=COBBLEVERSE - Shaders\n';

test('never targets Karamon, Cobblemon or Voxy Server Side', () => {
  for (const name of [
    'karamon-1.0.0.jar',
    'karamon-cosmetica-1.0.0.jar',
    'Cobblemon-fabric-1.7.3+1.21.1.jar',
    'lootbox-1.0.0.jar',
    'voxy-server-side-0.14.0-fabric.jar',
    'voxy-server-side-fabric.jar',
    'iris-fabric-1.8.14-beta.1+mc1.21.1.jar',
    'sodium-fabric-0.8.12+mc1.21.1.jar',
    'voxy-0.2.15-beta+mc1.21.1.jar.disabled',
    'particular-1.21.1-Fabric-1.5.5.jar',
  ]) {
    assert.equal(potatoModFor(name), null, name);
  }
  assert.equal(potatoModFor('voxy-0.2.15-beta+mc1.21.1.jar')?.id, 'voxy');
  assert.equal(potatoModFor('particlerain-4.0.0-beta.10+1.21.1-fabric.jar')?.id, 'particlerain');
  assert.equal(potatoModFor('sound-physics-remastered-fabric-1.21.1-1.5.1.jar')?.id, 'sound_physics_remastered');
});

test('on then off: settings, shaders and mods come back as they were', () => {
  const voxy = jar('voxy');
  const jars = ['voxy-0.2.15-beta+mc1.21.1.jar', 'voxy-server-side-0.14.0-fabric.jar', 'karamon-1.0.0.jar', 'particular-1.0.jar'];
  const instance = gameDir({
    'voxy-0.2.15-beta+mc1.21.1.jar': voxy,
    'voxy-server-side-0.14.0-fabric.jar': jar('lss'),
    'karamon-1.0.0.jar': jar('karamon'),
    'particular-1.0.jar': jar('something-else'),
  });
  const mods = instance.modsDir;
  fs.writeFileSync(instance.optionsFile, OPTIONS);
  fs.writeFileSync(instance.irisProperties, IRIS);

  const on = potato(instance, true, jars);
  assert.deepEqual(
    on.filter((l) => l.includes('fichier ignoré')),
    [],
  );
  assert.match(on.join('\n'), /désactivé : Voxy/);
  assert.ok(fs.existsSync(path.join(mods, 'voxy-0.2.15-beta+mc1.21.1.jar.disabled')));
  assert.ok(!fs.existsSync(path.join(mods, 'voxy-0.2.15-beta+mc1.21.1.jar')));
  for (const kept of ['voxy-server-side-0.14.0-fabric.jar', 'karamon-1.0.0.jar', 'particular-1.0.jar']) {
    assert.ok(fs.existsSync(path.join(mods, kept)), kept);
  }
  assert.match(fs.readFileSync(instance.optionsFile, 'utf8'), /^renderDistance:6$/m);
  assert.match(fs.readFileSync(instance.irisProperties, 'utf8'), /^enableShaders=false$/m);

  potato(instance, true, jars);
  assert.ok(fs.existsSync(path.join(mods, 'voxy-0.2.15-beta+mc1.21.1.jar.disabled')));

  const off = potato(instance, false, jars);
  assert.match(off.join('\n'), /réactivé : Voxy/);
  assert.deepEqual(fs.readFileSync(path.join(mods, 'voxy-0.2.15-beta+mc1.21.1.jar')), voxy);
  assert.ok(!fs.existsSync(path.join(mods, 'voxy-0.2.15-beta+mc1.21.1.jar.disabled')));
  assert.equal(fs.readFileSync(instance.optionsFile, 'utf8'), OPTIONS);
  assert.equal(fs.readFileSync(instance.irisProperties, 'utf8'), IRIS);
  fs.rmSync(instance.dir, { recursive: true, force: true });
});

test('a mod update while on: the new jar is switched off, the old switched-off one removed', () => {
  const instance = gameDir({ 'particlerain-1.0.jar': jar('particlerain') });
  potato(instance, true, ['particlerain-1.0.jar']);
  fs.writeFileSync(path.join(instance.modsDir, 'particlerain-2.0.jar'), jar('particlerain'));
  potato(instance, true, ['particlerain-2.0.jar']);
  assert.deepEqual(fs.readdirSync(instance.modsDir), ['particlerain-2.0.jar.disabled']);
  fs.rmSync(instance.dir, { recursive: true, force: true });
});

test('missing files, an empty folder and a corrupt state never throw', () => {
  const instance = new GameInstance(fs.mkdtempSync(path.join(os.tmpdir(), 'karamon-potato-empty-')));
  assert.deepEqual(potato(instance, true, null), ['Graphismes Léger.']);
  assert.deepEqual(potato(instance, false, null), ['Graphismes Beau.']);
  fs.writeFileSync(instance.potatoState, '\0\0\0');
  fs.writeFileSync(instance.modTogglesState, '\0\0\0');
  assert.deepEqual(potato(instance, false, null), ['Graphismes Beau.']);
  fs.mkdirSync(instance.configDir);
  fs.writeFileSync(path.join(instance.configDir, 'sodium-options.json'), '{ broken');
  const lines = potato(instance, true, null);
  assert.equal(lines.filter((l) => l.startsWith('Graphismes, fichier ignoré')).length, 1);
  assert.equal(fs.readFileSync(path.join(instance.configDir, 'sodium-options.json'), 'utf8'), '{ broken');
  fs.rmSync(instance.dir, { recursive: true, force: true });
});

test('turning the mode off after the switched-off jar was deleted forgets it, so the sync downloads it again', () => {
  const instance = gameDir({ 'voxy-0.3.jar': jar('voxy') });
  potato(instance, true, ['voxy-0.3.jar']);
  fs.rmSync(path.join(instance.modsDir, 'voxy-0.3.jar.disabled'));
  const off = potato(instance, false, ['voxy-0.3.jar']);
  assert.deepEqual(
    off.filter((l) => l.includes('fichier ignoré')),
    [],
  );
  potato(instance, true, ['voxy-0.3.jar']);
  assert.deepEqual(fs.readdirSync(instance.modsDir), []);
  fs.rmSync(instance.dir, { recursive: true, force: true });
});

test('a jar switched off by an older launcher comes back when the mode is turned off', () => {
  const instance = gameDir({ 'voxy-0.3.jar.disabled': jar('voxy') });
  fs.writeFileSync(instance.potatoState, JSON.stringify({ version: 1, files: {}, mods: ['voxy-0.3.jar'] }));
  potato(instance, false, ['voxy-0.3.jar']);
  assert.deepEqual(fs.readdirSync(instance.modsDir), ['voxy-0.3.jar']);
  fs.rmSync(instance.dir, { recursive: true, force: true });
});

test('light then balanced: distances come back up to the balanced values and only Voxy stays off', () => {
  const jars = ['voxy-0.3.jar', 'particlerain-1.0.jar', 'karamon-1.0.0.jar'];
  const instance = gameDir({
    'voxy-0.3.jar': jar('voxy'),
    'particlerain-1.0.jar': jar('particlerain'),
    'karamon-1.0.0.jar': jar('karamon'),
  });
  fs.writeFileSync(instance.optionsFile, 'renderDistance:12\nsimulationDistance:12\nparticles:0\nrenderClouds:"true"\ngraphicsMode:1\n');
  fs.writeFileSync(instance.irisProperties, IRIS);

  graphics(instance, 'light', jars);
  assert.match(fs.readFileSync(instance.optionsFile, 'utf8'), /^renderDistance:6$/m);
  assert.deepEqual(fs.readdirSync(instance.modsDir).sort(), [
    'karamon-1.0.0.jar',
    'particlerain-1.0.jar.disabled',
    'voxy-0.3.jar.disabled',
  ]);

  const balanced = graphics(instance, 'balanced', jars);
  assert.deepEqual(
    balanced.filter((l) => l.includes('fichier ignoré')),
    [],
  );
  assert.match(balanced.join('\n'), /réactivé : Particle Rain/);
  const options = fs.readFileSync(instance.optionsFile, 'utf8');
  assert.match(options, /^renderDistance:8$/m);
  assert.match(options, /^simulationDistance:5$/m);
  assert.match(options, /^particles:1$/m);
  assert.match(options, /^renderClouds:"fast"$/m);
  assert.match(options, /^graphicsMode:1$/m);
  assert.match(fs.readFileSync(instance.irisProperties, 'utf8'), /^enableShaders=false$/m);
  assert.deepEqual(fs.readdirSync(instance.modsDir).sort(), ['karamon-1.0.0.jar', 'particlerain-1.0.jar', 'voxy-0.3.jar.disabled']);

  graphics(instance, 'full', jars);
  assert.equal(
    fs.readFileSync(instance.optionsFile, 'utf8'),
    'renderDistance:12\nsimulationDistance:12\nparticles:0\nrenderClouds:"true"\ngraphicsMode:1\n',
  );
  assert.equal(fs.readFileSync(instance.irisProperties, 'utf8'), IRIS);
  assert.deepEqual(fs.readdirSync(instance.modsDir).sort(), [...jars].sort());
  fs.rmSync(instance.dir, { recursive: true, force: true });
});

test('balanced keeps a setting the player already set lower', () => {
  const instance = gameDir({});
  fs.writeFileSync(instance.optionsFile, 'renderDistance:4\nsimulationDistance:12\n');
  graphics(instance, 'balanced', null);
  const options = fs.readFileSync(instance.optionsFile, 'utf8');
  assert.match(options, /^renderDistance:4$/m);
  assert.match(options, /^simulationDistance:5$/m);
  fs.rmSync(instance.dir, { recursive: true, force: true });
});

test('a state written before presets existed is read as light and restored as such', () => {
  const instance = gameDir({});
  fs.writeFileSync(instance.optionsFile, 'renderDistance:12\n');
  graphics(instance, 'light', null);
  const state = JSON.parse(fs.readFileSync(instance.potatoState, 'utf8'));
  delete state.preset;
  fs.writeFileSync(instance.potatoState, JSON.stringify(state));
  graphics(instance, 'balanced', null);
  assert.match(fs.readFileSync(instance.optionsFile, 'utf8'), /^renderDistance:8$/m);
  graphics(instance, 'full', null);
  assert.equal(fs.readFileSync(instance.optionsFile, 'utf8'), 'renderDistance:12\n');
  fs.rmSync(instance.dir, { recursive: true, force: true });
});

const SODIUM = JSON.stringify(
  {
    quality: { weather_quality: 'DEFAULT', leaves_quality: 'FANCY', enable_vignette: true },
    performance: {
      use_entity_culling: false,
      use_fog_occlusion: false,
      use_block_face_culling: false,
      animate_only_visible_textures: false,
    },
  },
  null,
  2,
);

function sodiumOptions(instance: GameInstance): { quality: Record<string, unknown>; performance: Record<string, unknown> } {
  return JSON.parse(fs.readFileSync(path.join(instance.configDir, 'sodium-options.json'), 'utf8'));
}

test('balanced turns on the Sodium culling optimisations only, and Beau turns them back off', () => {
  const instance = gameDir({});
  fs.writeFileSync(path.join(instance.configDir, 'sodium-options.json'), SODIUM);
  graphics(instance, 'balanced', null);
  const balanced = sodiumOptions(instance);
  assert.deepEqual(balanced.quality, { weather_quality: 'DEFAULT', leaves_quality: 'FANCY', enable_vignette: true });
  assert.deepEqual(balanced.performance, {
    use_entity_culling: true,
    use_fog_occlusion: true,
    use_block_face_culling: true,
    animate_only_visible_textures: true,
  });
  graphics(instance, 'full', null);
  assert.deepEqual(JSON.parse(fs.readFileSync(path.join(instance.configDir, 'sodium-options.json'), 'utf8')), JSON.parse(SODIUM));
  fs.rmSync(instance.dir, { recursive: true, force: true });
});

test(
  'a file that cannot be restored while switching preset keeps its backup, so Beau still brings it back',
  { skip: cannotMakeFilesInaccessible },
  () => {
    const instance = gameDir({});
    const sodium = path.join(instance.configDir, 'sodium-options.json');
    fs.writeFileSync(instance.optionsFile, 'renderDistance:12\n');
    fs.writeFileSync(sodium, SODIUM);
    graphics(instance, 'light', null);
    assert.equal(sodiumOptions(instance).quality.leaves_quality, 'FAST');

    makeInaccessible(sodium);
    const balanced = graphics(instance, 'balanced', null);
    makeAccessible(sodium);
    assert.equal(balanced.filter((l) => l.includes('fichier ignoré')).length, 1);
    assert.match(fs.readFileSync(instance.optionsFile, 'utf8'), /^renderDistance:8$/m);

    graphics(instance, 'full', null);
    assert.equal(fs.readFileSync(instance.optionsFile, 'utf8'), 'renderDistance:12\n');
    assert.deepEqual(JSON.parse(fs.readFileSync(sodium, 'utf8')), JSON.parse(SODIUM));
    fs.rmSync(instance.dir, { recursive: true, force: true });
  },
);

test('a file that cannot be restored when going back to Beau is restored on the next try', { skip: cannotMakeFilesInaccessible }, () => {
  const instance = gameDir({});
  const sodium = path.join(instance.configDir, 'sodium-options.json');
  fs.writeFileSync(sodium, SODIUM);
  graphics(instance, 'light', null);

  makeInaccessible(sodium);
  graphics(instance, 'full', null);
  makeAccessible(sodium);
  assert.equal(sodiumOptions(instance).quality.leaves_quality, 'FAST');

  graphics(instance, 'full', null);
  assert.deepEqual(JSON.parse(fs.readFileSync(sodium, 'utf8')), JSON.parse(SODIUM));
  fs.rmSync(instance.dir, { recursive: true, force: true });
});

test('a mod the graphics preset stops switching off is credited to the graphics preset, even when the Sodium switch triggered the pass', () => {
  const jars = ['voxy-0.3.jar', 'particlerain-1.0.jar'];
  const instance = gameDir({ 'voxy-0.3.jar': jar('voxy'), 'particlerain-1.0.jar': jar('particlerain') });
  graphics(instance, 'light', jars);
  const lines = graphics(instance, 'balanced', jars, 'sodium');
  assert.ok(
    lines.some((l) => /^Graphismes Équilibré : .*réactivé : Particle Rain/.test(l)),
    lines.join('\n'),
  );
  assert.ok(!lines.some((l) => l.startsWith('Sodium') && l.includes('Particle Rain')), lines.join('\n'));
  fs.rmSync(instance.dir, { recursive: true, force: true });
});

function leftoverParticular(withHeldBy: boolean): void {
  const voxy = 'voxy-0.2.15-beta+mc1.21.1.jar';
  const particular = 'particular-1.0.jar';
  const instance = gameDir({ [`${particular}.disabled`]: jar('particular') });
  fs.writeFileSync(path.join(instance.modsDir, `${voxy}.disabled`), jar('voxy'));
  const state = withHeldBy
    ? { version: 1, parked: [particular, voxy], heldBy: { [particular]: ['graphics'], [voxy]: ['graphics'] } }
    : { version: 1, parked: [particular, voxy] };
  fs.writeFileSync(instance.modTogglesState, JSON.stringify(state, null, 2));
  const packJars = [particular, voxy];

  const first = graphics(instance, 'light', packJars);
  assert.match(first.join('\n'), /réactivé : particular-1\.0\.jar/);
  assert.ok(fs.existsSync(path.join(instance.modsDir, particular)));
  assert.ok(!fs.existsSync(path.join(instance.modsDir, `${particular}.disabled`)));
  assert.ok(fs.existsSync(path.join(instance.modsDir, `${voxy}.disabled`)));
  assert.ok(!fs.existsSync(path.join(instance.modsDir, voxy)));
  const afterFirst = fs.readFileSync(instance.modTogglesState, 'utf8');
  assert.ok(!afterFirst.includes(particular), afterFirst);
  assert.ok(afterFirst.includes(voxy), afterFirst);

  const second = graphics(instance, 'light', packJars);
  assert.ok(!second.some((l) => l.includes('réactivé') || l.includes('désactivé')), second.join('\n'));
  assert.equal(fs.readFileSync(instance.modTogglesState, 'utf8'), afterFirst);
  assert.deepEqual(fs.readdirSync(instance.modsDir).sort(), [particular, `${voxy}.disabled`]);
  fs.rmSync(instance.dir, { recursive: true, force: true });
}

test('a Particular jar parked by the 2.0.55 Léger preset comes back on the next light launch, and the state forgets it', () => {
  leftoverParticular(true);
});

test('a parked Particular jar whose state has no heldBy comes back on the next light launch too', () => {
  leftoverParticular(false);
});
