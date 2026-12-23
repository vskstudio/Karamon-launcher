import assert from 'node:assert/strict';
import { test } from 'node:test';
import fs from 'fs';
import os from 'os';
import path from 'path';
import { fileURLToPath } from 'url';
import { OptionsWriter } from './OptionsWriter.ts';
import { GameInstance } from '../../shared/GameInstance.ts';

function findRepoRoot(start: string): string {
  let dir = start;
  for (let i = 0; i < 8; i++) {
    if (fs.existsSync(path.join(dir, 'content', 'client-options.json'))) return dir;
    dir = path.dirname(dir);
  }
  throw new Error('content/client-options.json introuvable depuis ' + start);
}

const ROOT = findRepoRoot(path.dirname(fileURLToPath(import.meta.url)));
const CLIENT_OPTIONS = path.join(ROOT, 'content', 'client-options.json');

test('client-options.json keeps Karamon UI on top and the modded Cobblemon interface right above the base one', () => {
  const opts = JSON.parse(fs.readFileSync(CLIENT_OPTIONS, 'utf8')) as { resourcePacks: string[] };
  assert.equal(opts.resourcePacks.at(-1), 'file/Karamon UI');
  const idxInterface = opts.resourcePacks.indexOf('file/Cobblemon Interface v1.6.0.zip');
  const idxModded = opts.resourcePacks.indexOf('file/Cobblemon Interface Modded v1.9.4.zip');
  assert.ok(idxInterface >= 0 && idxModded === idxInterface + 1);
});

test('forceResourcePacks updates defaultoptions when present', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'karamon-defaultoptions-'));
  const defaults = path.join(dir, 'config', 'defaultoptions');
  fs.mkdirSync(defaults, { recursive: true });
  fs.writeFileSync(
    path.join(defaults, 'options.txt'),
    'resourcePacks:["vanilla","file/Old.zip"]\nlanguage:fr_fr\n',
    'utf8',
  );
  new OptionsWriter(new GameInstance(dir)).forceResourcePacks(['vanilla', 'file/Karamon UI']);
  const text = fs.readFileSync(path.join(defaults, 'options.txt'), 'utf8');
  assert.match(text, /resourcePacks:\["vanilla","file\/Karamon UI"\]/);
  assert.doesNotMatch(text, /Old\.zip/);
  fs.rmSync(dir, { recursive: true, force: true });
});

test('forceResourcePacks rewrites the list instead of appending', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'karamon-options-'));
  fs.writeFileSync(
    path.join(dir, 'options.txt'),
    'fov:0.0\nresourcePacks:["vanilla","file/Old.zip"]\nlanguage:fr_fr\n',
    'utf8',
  );
  const writer = new OptionsWriter(new GameInstance(dir));
  writer.forceResourcePacks(['vanilla', 'fabric', 'file/Karamon UI']);
  const text = fs.readFileSync(path.join(dir, 'options.txt'), 'utf8');
  assert.match(text, /resourcePacks:\["vanilla","fabric","file\/Karamon UI"\]/);
  assert.doesNotMatch(text, /Old\.zip/);
  assert.match(text, /fov:0.0/);
  fs.rmSync(dir, { recursive: true, force: true });
});

test('ensureShader overwrites the Iris pack name', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'karamon-iris-'));
  const iris = path.join(dir, 'config', 'iris.properties');
  fs.mkdirSync(path.dirname(iris), { recursive: true });
  fs.writeFileSync(iris, 'enableShaders=false\nshaderPack=OFF\n', 'utf8');
  new OptionsWriter(new GameInstance(dir)).ensureShader('COBBLEVERSE - Shaders', true);
  const text = fs.readFileSync(iris, 'utf8');
  assert.match(text, /^shaderPack=COBBLEVERSE - Shaders$/m);
  assert.match(text, /^enableShaders=true$/m);
  fs.rmSync(dir, { recursive: true, force: true });
});

test('options.txt n’est pas réécrit quand rien ne change', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'karamon-options-'));
  const writer = new OptionsWriter(new GameInstance(dir));
  writer.forceResourcePacks(['vanilla', 'file/Karamon UI']);
  const file = path.join(dir, 'options.txt');
  const before = fs.statSync(file).ino;
  writer.forceResourcePacks(['vanilla', 'file/Karamon UI']);
  assert.equal(fs.statSync(file).ino, before);
  writer.forceResourcePacks(['vanilla']);
  assert.match(fs.readFileSync(file, 'utf8'), /^resourcePacks:\["vanilla"\]$/m);
  fs.rmSync(dir, { recursive: true, force: true });
});
