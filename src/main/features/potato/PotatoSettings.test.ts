import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  IRIS_RULES,
  OPTIONS_RULES,
  SODIUM_RULES,
  applyRules,
  emptyBackup,
  firstRunMemoryMb,
  jsonDoc,
  keyValueDoc,
  lowEndReasons,
  potatoJvmArgs,
  potatoMemoryCapMb,
  potatoMemoryMb,
  restoreRules,
  type GpuDevice,
} from './PotatoSettings.ts';

test('options.txt: an unreadable value is lowered to the cheap value, an already cheap one is left alone', () => {
  const doc = keyValueDoc('renderDistance:abc\nrenderClouds:"weird"\nparticles:2\ngraphicsMode:0\n', ':');
  const written = applyRules(doc, OPTIONS_RULES, emptyBackup());
  assert.equal(doc.get('renderDistance'), '6');
  assert.equal(doc.get('renderClouds'), '"false"');
  assert.ok(!written.includes('particles'));
  assert.ok(!written.includes('graphicsMode'));
});

test('options.txt: only lowers, keeps unknown lines and CRLF, then restores the player values', () => {
  const original = [
    'version:3955',
    'renderDistance:16',
    'simulationDistance:4',
    'graphicsMode:1',
    'ao:true',
    'particles:1',
    'renderClouds:"fast"',
    'entityShadows:false',
    'mipmapLevels:4',
    'entityDistanceScaling:1.0',
    'resourcePacks:["vanilla"]',
    '',
  ].join('\r\n');
  const doc = keyValueDoc(original, ':');
  const backup = emptyBackup();
  const written = applyRules(doc, OPTIONS_RULES, backup);
  const text = doc.serialize();

  assert.match(text, /\r\nrenderDistance:6\r\n/);
  assert.match(text, /\r\nsimulationDistance:4\r\n/, 'already lower than 5: untouched');
  assert.match(text, /\r\ngraphicsMode:0\r\n/);
  assert.match(text, /\r\nao:false\r\n/);
  assert.match(text, /\r\nparticles:2\r\n/);
  assert.match(text, /\r\nrenderClouds:"false"\r\n/);
  assert.match(text, /\r\nentityDistanceScaling:0.75\r\n/);
  assert.match(text, /resourcePacks:\["vanilla"\]/);
  assert.match(text, /biomeBlendRadius:0/, 'absent key added at its lowered value');
  assert.ok(text.endsWith('\r\n'));
  assert.ok(!written.includes('simulationDistance'));
  assert.ok(!written.includes('entityShadows'));
  assert.equal(backup.before.renderDistance, '16');
  assert.equal(backup.before.biomeBlendRadius, null);

  const again = keyValueDoc(text, ':');
  assert.deepEqual(applyRules(again, OPTIONS_RULES, backup), []);
  assert.equal(backup.before.renderDistance, '16');

  const played = keyValueDoc(text.replace('renderClouds:"false"', 'renderClouds:"true"'), ':');
  const restored = restoreRules(played, backup);
  const back = played.serialize();
  assert.ok(!restored.includes('renderClouds'));
  assert.match(back, /\r\nrenderClouds:"true"\r\n/, 'the player choice made since stays');
  assert.match(back, /\r\nrenderDistance:16\r\n/);
  assert.match(back, /\r\ngraphicsMode:1\r\n/);
  assert.match(back, /\r\nao:true\r\n/);
  assert.match(back, /\r\nentityDistanceScaling:1.0\r\n/);
  assert.doesNotMatch(back, /biomeBlendRadius/, 'a key the mode added is removed again');
  assert.equal(back, original.replace('renderClouds:"fast"', 'renderClouds:"true"'));
});

test('a second apply does not overwrite the backup taken when the mode was turned on', () => {
  const backup = emptyBackup();
  const doc = keyValueDoc('renderDistance:12\n', ':');
  applyRules(doc, OPTIONS_RULES, backup);
  doc.set('renderDistance', '10');
  applyRules(doc, OPTIONS_RULES, backup);
  assert.equal(doc.get('renderDistance'), '6');
  assert.equal(backup.before.renderDistance, '12');
});

test('iris.properties keeps comments and the selected shader', () => {
  const doc = keyValueDoc('#Iris\nenableShaders=true\nshaderPack=COBBLEVERSE - Shaders\n', '=');
  const backup = emptyBackup();
  applyRules(doc, IRIS_RULES, backup);
  assert.equal(doc.serialize(), '#Iris\nenableShaders=false\nshaderPack=COBBLEVERSE - Shaders\n');
  restoreRules(doc, backup);
  assert.equal(doc.serialize(), '#Iris\nenableShaders=true\nshaderPack=COBBLEVERSE - Shaders\n');
});

test('sodium-options.json: dotted paths, fast leaves, restore', () => {
  const original = JSON.stringify(
    {
      quality: { weather_quality: 'DEFAULT', leaves_quality: 'FANCY', enable_vignette: true },
      performance: { use_entity_culling: false, use_fog_occlusion: true },
      notifications: { has_seen_donation_prompt: true },
    },
    null,
    2,
  );
  const doc = jsonDoc(original);
  const backup = emptyBackup();
  applyRules(doc, SODIUM_RULES, backup);
  const lowered = JSON.parse(doc.serialize());
  assert.equal(lowered.quality.leaves_quality, 'FAST');
  assert.equal(lowered.quality.weather_quality, 'FAST');
  assert.equal(lowered.quality.enable_vignette, false);
  assert.equal(lowered.performance.use_entity_culling, true);
  assert.equal(lowered.performance.use_block_face_culling, undefined);
  assert.equal(lowered.notifications.has_seen_donation_prompt, true);

  restoreRules(doc, backup);
  assert.deepEqual(JSON.parse(doc.serialize()), JSON.parse(original));
  assert.throws(() => jsonDoc('[1, 2]'));
});

test('lowEndReasons: RAM, Intel-only GPU, few threads', () => {
  assert.deepEqual(lowEndReasons({ totalMemMb: 16000, cpuCount: 12, gpus: [{ vendorId: 0x10de }] }), []);
  assert.deepEqual(lowEndReasons({ totalMemMb: 7900, cpuCount: 8, gpus: [] }), ['7,7 Go de RAM']);
  assert.deepEqual(lowEndReasons({ totalMemMb: 8704, cpuCount: 8, gpus: [] }), ['8,5 Go de RAM']);
  assert.deepEqual(lowEndReasons({ totalMemMb: 8705, cpuCount: 8, gpus: [] }), []);
  assert.deepEqual(lowEndReasons({ totalMemMb: 8192, cpuCount: 8, gpus: [] }), ['8 Go de RAM']);
  assert.deepEqual(lowEndReasons({ totalMemMb: 16000, cpuCount: 8, gpus: [{ vendorId: 0x8086 }] }), ['carte graphique intégrée']);
  assert.deepEqual(lowEndReasons({ totalMemMb: 16000, cpuCount: 8, gpus: [{ vendorId: 0x8086 }, { vendorId: 0x10de }] }), []);
  assert.deepEqual(lowEndReasons({ totalMemMb: 16000, cpuCount: 8, gpus: [{ vendorId: 0x1ae0 }] }), []);
  assert.deepEqual(lowEndReasons({ totalMemMb: 12000, cpuCount: 4, gpus: [] }), ['4 threads']);
});

const NVIDIA_GPU = { vendorId: 0x10de, deviceId: 0x2684 };
const ARC_GPU = { vendorId: 0x8086, deviceId: 0x56a0 };
const amd = (deviceId?: number): GpuDevice => ({ vendorId: 0x1002, deviceId });
const gpuReasons = (...gpus: GpuDevice[]): string[] => lowEndReasons({ totalMemMb: 16000, cpuCount: 12, gpus });

test('a PC with only a small AMD integrated GPU is modest', () => {
  for (const id of [0x130f, 0x9874, 0x98e4, 0x15dd, 0x15d8, 0x1636, 0x164c, 0x1638, 0x15e7, 0x164e, 0x1506, 0x13c0]) {
    assert.deepEqual(gpuReasons(amd(id)), ['carte graphique intégrée'], id.toString(16));
  }
});

test('a dedicated AMD card is never modest, alone or next to an integrated GPU', () => {
  for (const id of [0x6fdf, 0x687f, 0x73ff, 0x7480, 0x7550]) {
    assert.deepEqual(gpuReasons(amd(id)), [], id.toString(16));
    assert.deepEqual(gpuReasons(amd(0x1638), amd(id)), [], id.toString(16));
    assert.deepEqual(gpuReasons(amd(id), amd(0x164e)), [], id.toString(16));
  }
});

test('a small AMD integrated GPU next to an NVIDIA or Intel Arc card is not modest', () => {
  assert.deepEqual(gpuReasons(amd(0x1638), NVIDIA_GPU), []);
  assert.deepEqual(gpuReasons(amd(0x164e), ARC_GPU), []);
});

test('recent and powerful AMD integrated GPUs are not modest', () => {
  for (const id of [0x1681, 0x15bf, 0x1900, 0x150e, 0x1586]) assert.deepEqual(gpuReasons(amd(id)), [], id.toString(16));
});

test('an AMD GPU with a missing or unknown id is not called modest', () => {
  assert.deepEqual(gpuReasons(amd()), []);
  assert.deepEqual(gpuReasons(amd(0)), []);
  assert.deepEqual(gpuReasons(amd(0xffff)), []);
  assert.deepEqual(gpuReasons(amd(0x1638), amd()), []);
  assert.deepEqual(gpuReasons({ vendorId: 0x10de, deviceId: 0x1638 }), []);
});

test('potato memory: capped on 8 Go or less, never raised, untouched above', () => {
  assert.equal(potatoMemoryCapMb(16000), null);
  assert.equal(potatoMemoryCapMb(7900), 4096);
  assert.equal(potatoMemoryCapMb(6000), 4096);
  assert.equal(potatoMemoryCapMb(3900), 2048);
  assert.equal(potatoMemoryMb(7900, 12288), 4096);
  assert.equal(potatoMemoryMb(7900, 2560), 2560);
  assert.equal(potatoMemoryMb(16000, 12288), 12288);
  for (const total of [3000, 4000, 6000, 8192, 8704]) {
    assert.ok(potatoMemoryMb(total, 99999) < total, `${total} Mo`);
  }
});

test('first install memory: the small PC cap up to 8.5 Go of RAM, then 60 % of the RAM in 512 Mo steps up to the default', () => {
  assert.equal(firstRunMemoryMb(32768, 12288), 12288);
  assert.equal(firstRunMemoryMb(16000, 12288), 9216);
  assert.equal(firstRunMemoryMb(12000, 12288), 7168);
  assert.equal(firstRunMemoryMb(7900, 12288), 4096);
  assert.equal(firstRunMemoryMb(3900, 12288), 2048);
  assert.equal(firstRunMemoryMb(8705, 12288), 5120);
  assert.equal(firstRunMemoryMb(0, 12288), 12288);
});

test('potato JVM flags only when the player chose no collector', () => {
  assert.deepEqual(potatoJvmArgs(''), ['-XX:+UseG1GC', '-XX:MaxGCPauseMillis=50', '-XX:+UseStringDeduplication']);
  assert.deepEqual(potatoJvmArgs('-XX:+UseZGC -XX:+ZGenerational'), []);
  assert.deepEqual(potatoJvmArgs('-XX:+UseSerialGC -XX:TieredStopAtLevel=1'), []);
});
