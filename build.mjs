#!/usr/bin/env node
import { build, context } from 'esbuild';
import { copyFile, mkdir, rm } from 'fs/promises';
import path from 'path';

const watch = process.argv.includes('--watch');
const outDir = 'dist';

const staticFiles = ['src/index.html', 'content/pack.json', 'content/client-options.json'];

const targets = [
  {
    options: {
      entryPoints: ['src/main/main.ts'],
      outfile: `${outDir}/main.cjs`,
      platform: 'node',
      format: 'cjs',
      target: 'node20',
      external: ['electron'],
    },
  },
  {
    options: {
      entryPoints: ['src/preload/preload.ts'],
      outfile: `${outDir}/preload.cjs`,
      platform: 'node',
      format: 'cjs',
      target: 'node20',
      external: ['electron'],
    },
  },
  {
    options: {
      entryPoints: ['src/renderer/main.tsx'],
      outfile: `${outDir}/renderer.js`,
      platform: 'browser',
      format: 'iife',
      target: 'es2022',
      jsx: 'automatic',
      jsxImportSource: 'preact',
      loader: { '.png': 'dataurl', '.webp': 'file', '.mp4': 'file' },
      assetNames: 'assets/[name]-[hash]',
    },
  },
];

const commonOptions = {
  bundle: true,
  sourcemap: true,
  logLevel: 'info',
  minify: !watch,
};

async function copyStatic() {
  await mkdir(outDir, { recursive: true });
  await Promise.all(staticFiles.map((file) => copyFile(file, path.join(outDir, path.basename(file)))));
}

async function clean() {
  await rm(outDir, { recursive: true, force: true });
}

async function buildAll() {
  await clean();
  await copyStatic();
  await Promise.all(targets.map((t) => build({ ...commonOptions, ...t.options })));
  console.log('build: done.');
}

async function watchAll() {
  await clean();
  await copyStatic();
  const ctxs = await Promise.all(targets.map((t) => context({ ...commonOptions, ...t.options })));
  await Promise.all(ctxs.map((c) => c.watch()));
  console.log('build: watching...');
}

if (watch) {
  await watchAll();
} else {
  await buildAll();
}
