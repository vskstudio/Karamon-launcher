import { watch } from 'node:fs';
import { rm } from 'node:fs/promises';
import path from 'node:path';

const SOURCE = path.join(import.meta.dirname, 'src');
const OUT_DIR = path.join(import.meta.dirname, 'src-tauri', 'dist');
const REBUILD_DELAY_MS = 50;

async function buildInterface(minify: boolean): Promise<void> {
  const started = performance.now();
  await rm(OUT_DIR, { recursive: true, force: true });
  const { outputs } = await Bun.build({
    entrypoints: [path.join(SOURCE, 'tauri', 'renderer.ts')],
    outdir: OUT_DIR,
    target: 'browser',
    format: 'iife',
    minify,
    sourcemap: 'linked',
    loader: { '.png': 'dataurl', '.webp': 'file', '.mp4': 'file' },
    naming: { entry: '[name].[ext]', asset: 'assets/[name]-[hash].[ext]' },
  });
  await Bun.write(path.join(OUT_DIR, 'index.html'), Bun.file(path.join(SOURCE, 'index.html')));
  console.log(`Interface construite en ${Math.round(performance.now() - started)} ms, ${outputs.length + 1} fichiers.`);
}

function watchInterface(): void {
  let scheduled: Timer | undefined;
  const rebuildSoon = (): void => {
    clearTimeout(scheduled);
    scheduled = setTimeout(() => void buildInterface(false).catch(console.error), REBUILD_DELAY_MS);
  };
  watch(SOURCE, { recursive: true }, rebuildSoon).on('error', console.error);
}

const watching = process.argv.includes('--watch');
await buildInterface(!watching);
if (watching) watchInterface();
