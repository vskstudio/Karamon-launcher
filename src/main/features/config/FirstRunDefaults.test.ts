import assert from 'node:assert/strict';
import { test } from 'node:test';
import fs from 'node:fs';
import path from 'node:path';
import { Config } from './Config.ts';
import { applyFirstRunDefaults, sizeLegacyDefaultMemory, type MachineProfile } from './FirstRunDefaults.ts';
import { GameInstance } from '../../shared/GameInstance.ts';
import { lowEndReasons } from '../potato/PotatoSettings.ts';
import { makeTempDir } from '../../shared/TempDir.fixture.ts';

const MODEST: MachineProfile = { totalMemMb: 7900, lowEndReasons: ['8 Go de RAM'] };
const GAMING: MachineProfile = { totalMemMb: 32768, lowEndReasons: [] };
const LAPTOP: MachineProfile = { totalMemMb: 16000, lowEndReasons: [] };
const AMD_LAPTOP: MachineProfile = {
  totalMemMb: 16000,
  lowEndReasons: lowEndReasons({ totalMemMb: 16000, cpuCount: 12, gpus: [{ vendorId: 0x1002, deviceId: 0x1638 }] }),
};

function setup(raw?: object): { config: Config; instance: GameInstance; file: string } {
  const dir = makeTempDir('karamon-first-run-');
  const file = path.join(dir, 'config.json');
  if (raw) fs.writeFileSync(file, JSON.stringify(raw), 'utf8');
  return { config: new Config(file, () => {}).load(), instance: new GameInstance(path.join(dir, 'game')), file };
}

test('a first install on a modest PC starts in Léger with memory sized to the machine', () => {
  const { config, instance } = setup();
  applyFirstRunDefaults(config, instance, MODEST, () => {});
  const saved = config.get();
  assert.equal(saved.graphicsPreset, 'light');
  assert.equal(saved.memoryMb, 4096);
  assert.equal(saved.potatoHintDismissed, true);
});

test('a first install on a comfortable PC starts in Beau, shaders included', () => {
  const { config, instance } = setup();
  applyFirstRunDefaults(config, instance, GAMING, () => {});
  assert.equal(config.get().graphicsPreset, 'full');
  assert.equal(config.get().memoryMb, 12288);
});

test('an existing config is never touched', () => {
  const { config, instance, file } = setup({ memoryMb: 8192 });
  const before = fs.readFileSync(file, 'utf8');
  applyFirstRunDefaults(config, instance, MODEST, () => {});
  assert.equal(fs.readFileSync(file, 'utf8'), before);
  assert.equal(config.get().graphicsPreset, 'full');
});

test('a player already in Équilibré stays there on a comfortable PC', () => {
  const { config, instance, file } = setup({ graphicsPreset: 'balanced' });
  const before = fs.readFileSync(file, 'utf8');
  applyFirstRunDefaults(config, instance, GAMING, () => {});
  assert.equal(fs.readFileSync(file, 'utf8'), before);
  assert.equal(config.get().graphicsPreset, 'balanced');
});

test('a first install on a PC with a small AMD integrated GPU starts in Léger', () => {
  const { config, instance } = setup();
  applyFirstRunDefaults(config, instance, AMD_LAPTOP, () => {});
  assert.equal(config.get().graphicsPreset, 'light');
  assert.equal(config.get().memoryMb, 9216);
});

test('updating from 2.0.54 on a PC with a small AMD integrated GPU changes no saved choice', () => {
  for (const graphicsPreset of ['light', 'balanced', 'full']) {
    for (const memoryMb of [6144, 12288]) {
      const saved = { graphicsPreset, memoryMb, potatoHintDismissed: true, memorySizedToMachine: true };
      const { config, instance, file } = setup(saved);
      const before = fs.readFileSync(file, 'utf8');
      applyFirstRunDefaults(config, instance, AMD_LAPTOP, () => {});
      sizeLegacyDefaultMemory(config, AMD_LAPTOP, () => {});
      assert.equal(fs.readFileSync(file, 'utf8'), before);
      assert.equal(config.get().graphicsPreset, graphicsPreset);
      assert.equal(config.get().memoryMb, memoryMb);
    }
  }
});

test('a game already played in this folder keeps its look even without a launcher config', () => {
  const { config, instance, file } = setup();
  fs.mkdirSync(instance.dir, { recursive: true });
  fs.writeFileSync(instance.optionsFile, 'renderDistance:16\n');
  applyFirstRunDefaults(config, instance, MODEST, () => {});
  assert.equal(fs.existsSync(file), false);
  assert.equal(config.get().graphicsPreset, 'full');
});

test('an existing player still on the old 12 Go default gets memory sized to the machine, once', () => {
  const { config } = setup({ memoryMb: 12288 });
  sizeLegacyDefaultMemory(config, LAPTOP, () => {});
  assert.equal(config.get().memoryMb, 9216);
  config.set({ memoryMb: 12288 });
  sizeLegacyDefaultMemory(config, LAPTOP, () => {});
  assert.equal(config.get().memoryMb, 12288);
});

test('a memory the player chose is kept, and a big machine keeps the old default', () => {
  const chosen = setup({ memoryMb: 8192 }).config;
  sizeLegacyDefaultMemory(chosen, LAPTOP, () => {});
  assert.equal(chosen.get().memoryMb, 8192);
  assert.equal(chosen.get().memorySizedToMachine, true);
  const big = setup({ memoryMb: 12288 }).config;
  sizeLegacyDefaultMemory(big, GAMING, () => {});
  assert.equal(big.get().memoryMb, 12288);
});

test('a first install is not sized a second time', () => {
  const { config, instance } = setup();
  applyFirstRunDefaults(config, instance, GAMING, () => {});
  sizeLegacyDefaultMemory(config, LAPTOP, () => {});
  assert.equal(config.get().memoryMb, 12288);
});
