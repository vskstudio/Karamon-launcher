import assert from 'node:assert/strict';
import { test } from 'node:test';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import zlib from 'node:zlib';
import { ShaderPolicy } from './ShaderChoice.ts';
import { OptionsWriter } from './OptionsWriter.ts';
import { GameInstance } from '../../shared/GameInstance.ts';

function game(): string {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'karamon-shader-'));
  fs.mkdirSync(path.join(dir, 'shaderpacks', 'KARAMON - Shader'), { recursive: true });
  fs.mkdirSync(path.join(dir, 'shaderpacks', 'Autre Shader'), { recursive: true });
  return dir;
}

function iris(dir: string): string {
  return fs.readFileSync(path.join(dir, 'config', 'iris.properties'), 'utf8');
}

function setIris(dir: string, pack: string, enabled: boolean): void {
  fs.mkdirSync(path.join(dir, 'config'), { recursive: true });
  fs.writeFileSync(path.join(dir, 'config', 'iris.properties'), `enableShaders=${enabled}\nshaderPack=${pack}\n`);
}

function launch(dir: string, revision: number): boolean {
  const policy = new ShaderPolicy(new GameInstance(dir));
  const applied = policy.applyChoice(new OptionsWriter(new GameInstance(dir)), 'KARAMON - Shader', true, revision);
  policy.save();
  return applied;
}

const crc = (s: string): number => zlib.crc32(Buffer.from(s));

test('1re installation : le shader du pack est sélectionné', () => {
  const dir = game();
  assert.equal(launch(dir, 0), true);
  assert.match(iris(dir), /^shaderPack=KARAMON - Shader$/m);
  assert.match(iris(dir), /^enableShaders=true$/m);
  fs.rmSync(dir, { recursive: true, force: true });
});

test('le choix du joueur (autre shader, ou shaders coupés) est gardé aux lancements suivants', () => {
  const dir = game();
  launch(dir, 0);
  setIris(dir, 'Autre Shader', false);
  for (let i = 0; i < 3; i++) assert.equal(launch(dir, 0), false);
  assert.match(iris(dir), /^shaderPack=Autre Shader$/m);
  assert.match(iris(dir), /^enableShaders=false$/m);
  fs.rmSync(dir, { recursive: true, force: true });
});

test('un joueur déjà installé avant cette version garde son choix', () => {
  const dir = game();
  setIris(dir, 'Autre Shader', true);
  assert.equal(launch(dir, 0), false);
  assert.match(iris(dir), /^shaderPack=Autre Shader$/m);
  fs.rmSync(dir, { recursive: true, force: true });
});

test('shaderRevision relevé : le shader du pack est imposé une seule fois', () => {
  const dir = game();
  launch(dir, 1);
  setIris(dir, 'Autre Shader', false);
  assert.equal(launch(dir, 2), true);
  assert.match(iris(dir), /^shaderPack=KARAMON - Shader$/m);
  assert.match(iris(dir), /^enableShaders=true$/m);
  setIris(dir, 'Autre Shader', false);
  assert.equal(launch(dir, 2), false);
  assert.match(iris(dir), /^shaderPack=Autre Shader$/m);
  fs.rmSync(dir, { recursive: true, force: true });
});

test('le shader choisi est absent du dossier (Euphoria pas encore généré) : le choix est gardé', () => {
  const dir = game();
  launch(dir, 0);
  setIris(dir, 'ComplementaryUnbound_r5.9.3 + EuphoriaPatches_1.10.5', true);
  assert.equal(launch(dir, 0), false);
  assert.match(iris(dir), /^shaderPack=ComplementaryUnbound_r5\.9\.3 \+ EuphoriaPatches_1\.10\.5$/m);
  fs.rmSync(dir, { recursive: true, force: true });
});

test('aucun shader sélectionné (iris.properties effacé) : on remet celui du pack', () => {
  const dir = game();
  launch(dir, 0);
  fs.rmSync(path.join(dir, 'config', 'iris.properties'));
  assert.equal(launch(dir, 0), true);
  assert.match(iris(dir), /^shaderPack=KARAMON - Shader$/m);
  fs.rmSync(dir, { recursive: true, force: true });
});

test('réglages .txt : modifiés par le joueur = gardés, intacts = mis à jour, bump = remplacés', async () => {
  const dir = game();
  const txt = path.join(dir, 'shaderpacks', 'KARAMON - Shader.txt');
  let policy = new ShaderPolicy(new GameInstance(dir));
  policy.setRevision(1);
  assert.equal(await policy.keepSettings(txt, crc('v1')), false);
  fs.writeFileSync(txt, 'v1');
  policy.settingsInstalled(txt, crc('v1'));
  policy.applyChoice(new OptionsWriter(new GameInstance(dir)), 'KARAMON - Shader', true, 1);
  policy.save();
  policy = new ShaderPolicy(new GameInstance(dir));
  policy.setRevision(1);
  assert.equal(await policy.keepSettings(txt, crc('v2')), false);
  fs.writeFileSync(txt, 'v2');
  policy.settingsInstalled(txt, crc('v2'));
  policy.save();
  fs.writeFileSync(txt, 'mes réglages');
  policy = new ShaderPolicy(new GameInstance(dir));
  policy.setRevision(1);
  assert.equal(await policy.keepSettings(txt, crc('v3')), true);
  policy.save();
  assert.equal(fs.readFileSync(txt, 'utf8'), 'mes réglages');
  policy = new ShaderPolicy(new GameInstance(dir));
  policy.setRevision(2);
  assert.equal(await policy.keepSettings(txt, crc('v3')), false);
  fs.rmSync(dir, { recursive: true, force: true });
});

test('réglages .txt : une synchro interrompue avant l’écriture ne fait pas passer l’ancienne version pour celle du joueur', async () => {
  const dir = game();
  const txt = path.join(dir, 'shaderpacks', 'KARAMON - Shader.txt');
  let policy = new ShaderPolicy(new GameInstance(dir));
  policy.setRevision(1);
  await policy.keepSettings(txt, crc('v1'));
  fs.writeFileSync(txt, 'v1');
  policy.settingsInstalled(txt, crc('v1'));
  policy.applyChoice(new OptionsWriter(new GameInstance(dir)), 'KARAMON - Shader', true, 1);
  policy.save();

  policy = new ShaderPolicy(new GameInstance(dir));
  policy.setRevision(1);
  assert.equal(await policy.keepSettings(txt, crc('v2')), false);
  policy.save();

  policy = new ShaderPolicy(new GameInstance(dir));
  policy.setRevision(1);
  assert.equal(await policy.keepSettings(txt, crc('v2')), false);
  fs.rmSync(dir, { recursive: true, force: true });
});

test('réglages .txt : 1re synchro avec cette version, le fichier existant du joueur est gardé', async () => {
  const dir = game();
  const txt = path.join(dir, 'shaderpacks', 'KARAMON - Shader.txt');
  fs.writeFileSync(txt, 'mes réglages');
  const policy = new ShaderPolicy(new GameInstance(dir));
  assert.equal(await policy.keepSettings(txt, crc('pack')), true);
  fs.rmSync(dir, { recursive: true, force: true });
});
