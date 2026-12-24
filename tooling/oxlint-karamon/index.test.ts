import { afterAll, expect, test } from 'bun:test';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const project = fs.mkdtempSync(path.join(os.tmpdir(), 'oxlint-karamon-'));
afterAll(() => fs.rmSync(project, { recursive: true, force: true }));

const REFUSED: Readonly<Record<string, readonly string[]>> = {
  'import-boundaries': [
    "import { bridge } from '../tauri/LauncherBridge.ts';\nbridge();\n",
    "import type { TauriGlobal } from '../tauri/LauncherBridge.ts';\nexport let current: TauriGlobal;\n",
    "export * from '../tauri/bridge.ts';\n",
  ],
  'no-chained-type-assertions': ['export const port = (process.env as unknown) as number;\n'],
  'no-comments': ['// explication\nexport const port = 1;\n', '/** Le port. */\nexport const port = 1;\n'],
  'no-conditional-empty-object-spread': ['export const options = (on: boolean) => ({ ...(on ? { on } : {}) });\n'],
  'no-module-mocking': ["import { mock } from 'bun:test';\nmock.module('svelte', () => ({}));\n"],
  'no-reflect-access': ["export const port = Reflect.get(process, 'port');\n"],
};

const ACCEPTED: Readonly<Record<string, readonly string[]>> = {
  'import-boundaries': ["import { contract } from '../ipc/contract.ts';\ncontract();\n"],
  'no-chained-type-assertions': ["export const sides = ['a', 'b'] as const;\n"],
  'no-comments': ["#!/usr/bin/env bun\n// @ts-expect-error\nexport const port: number = '1';\n"],
  'no-conditional-empty-object-spread': ['export const options = (base: object) => ({ ...base, on: true });\n'],
  'no-module-mocking': ["import { spyOn } from 'bun:test';\nspyOn(process, 'cwd');\n"],
  'no-reflect-access': ['export const keys = Reflect.ownKeys(process);\n'],
};

function write(samples: Readonly<Record<string, readonly string[]>>, outcome: string): string[] {
  return Object.entries(samples).flatMap(([rule, sources]) =>
    sources.map((source, index) => {
      const name = `${rule}.${outcome}${index}.ts`;
      fs.writeFileSync(path.join(project, 'src/renderer', name), source);
      return name;
    }),
  );
}

test('chaque règle maison refuse ses contre-exemples et laisse passer le reste', () => {
  fs.mkdirSync(path.join(project, 'src/renderer'), { recursive: true });
  const refused = write(REFUSED, 'refused');
  write(ACCEPTED, 'accepted');
  const rules = Object.fromEntries(Object.keys(REFUSED).map((rule) => [`karamon/${rule}`, 'error']));
  const jsPlugins = [{ name: 'karamon', specifier: Bun.pathToFileURL(path.join(import.meta.dirname, 'index.ts')).href }];
  fs.writeFileSync(path.join(project, '.oxlintrc.json'), JSON.stringify({ jsPlugins, categories: { correctness: 'off' }, rules }));

  const lint = Bun.spawnSync([process.execPath, 'lint', '--no-script', '-f', 'unix', 'src'], { cwd: project, windowsHide: true });
  const report = lint.stdout.toString();

  const found = [...report.matchAll(/([\w-]+)(\.\w+\.ts):.*karamon\(([\w-]+)\)/g)].map(([, file, suffix, rule]) => {
    expect(rule).toBe(file);
    return `${file}${suffix}`;
  });
  expect([...new Set(found)].sort()).toEqual(refused.sort());
});
