#!/usr/bin/env node
import { build, context } from 'esbuild';
import { copyFile, mkdir, readFile, rm, writeFile } from 'fs/promises';
import path from 'path';

const watch = process.argv.includes('--watch');
const tauri = process.argv.includes('--tauri');
const outDir = tauri ? 'src-tauri/dist' : 'dist';

const electronTargets = [
  {
    name: 'main',
    options: {
      entryPoints: ['src/main/main.ts'],
      outfile: `${outDir}/main.cjs`,
      platform: 'node',
      format: 'cjs',
      target: 'node20',
      external: ['electron', 'adm-zip'],
    },
  },
  {
    name: 'preload',
    options: {
      entryPoints: ['src/preload/preload.ts'],
      outfile: `${outDir}/preload.cjs`,
      platform: 'node',
      format: 'cjs',
      target: 'node20',
      external: ['electron'],
    },
  },
];

const rendererTarget = {
  name: 'renderer',
  options: {
    entryPoints: [tauri ? 'src/tauri/main.ts' : 'src/renderer/main.tsx'],
    outfile: `${outDir}/renderer.js`,
    platform: 'browser',
    format: 'iife',
    target: 'es2022',
    jsx: 'automatic',
    jsxImportSource: 'preact',
    loader: { '.png': 'dataurl', '.webp': 'file' },
    assetNames: 'assets/[name]-[hash]',
  },
};

const targets = tauri ? [rendererTarget] : [...electronTargets, rendererTarget];

const commonOptions = {
  bundle: true,
  sourcemap: true,
  logLevel: 'info',
  minify: !watch,
};

async function writeTauriPage() {
  const page = await readFile('src/index.html', 'utf8');
  const allowed = page.replace("connect-src 'self'", "connect-src 'self' ipc: http://ipc.localhost");
  if (allowed === page) throw new Error("build: connect-src 'self' introuvable dans src/index.html.");
  await mkdir(outDir, { recursive: true });
  await writeFile(path.join(outDir, 'index.html'), allowed);
}

async function copyStatic() {
  if (tauri) return writeTauriPage();
  await mkdir(outDir, { recursive: true });
  await Promise.all([
    copyFile('src/index.html', path.join(outDir, 'index.html')),
  ]);
  const packJson = path.resolve('content', 'pack.json');
  try {
    await copyFile(packJson, path.join(outDir, 'pack.json'));
  } catch {
    console.warn('build: content/pack.json introuvable, défauts Cobbleverse V2.');
  }
  const clientOptions = path.resolve('content', 'client-options.json');
  try {
    await copyFile(clientOptions, path.join(outDir, 'client-options.json'));
  } catch {
    console.warn('build: content/client-options.json introuvable, ordre resource packs non forcé.');
  }
}

async function clean() {
  await rm(outDir, { recursive: true, force: true });
}

async function buildAll() {
  await clean();
  await copyStatic();
  await Promise.all(
    targets.map((t) => build({ ...commonOptions, ...t.options })),
  );
  console.log('build: done.');
}

async function watchAll() {
  await clean();
  await copyStatic();
  const ctxs = await Promise.all(
    targets.map((t) => context({ ...commonOptions, ...t.options })),
  );
  await Promise.all(ctxs.map((c) => c.watch()));
  console.log('build: watching...');
}

if (watch) {
  await watchAll();
} else {
  await buildAll();
}
