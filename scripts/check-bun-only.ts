import path from 'node:path';

const FORBIDDEN: Readonly<Record<string, string>> = {
  'shebang node': '^#!.*[/ ]node( |$)',
  'appel npm, pnpm, yarn ou npx': '(^|[^a-z-])(npm|pnpm|yarn|npx) [a-z]',
  'action setup-node': 'actions/setup-node',
  'module Node remplacé par Bun': "'node:(assert|assert/strict|child_process|test|url|timers/promises)'",
  'paquet Electron, esbuild, Preact ou types Node':
    '"(electron|electron-builder|electron-updater|esbuild|preact|@preact/signals|@types/node)":',
};
const ALLOWED = [':!*.md', ':!bun.lock', ':!scripts/check-bun-only.ts'];

let failed = false;
for (const [label, pattern] of Object.entries(FORBIDDEN)) {
  const search = Bun.spawnSync(['git', 'grep', '-nIE', pattern, '--', '.', ...ALLOWED], {
    cwd: path.dirname(import.meta.dirname),
    windowsHide: true,
  });
  if (search.exitCode === 1) {
    console.log(`Aucun ${label}`);
    continue;
  }
  failed = true;
  console.error(search.exitCode === 0 ? `Interdit, ${label} :\n${search.stdout.toString()}` : search.stderr.toString());
}
process.exitCode = failed ? 1 : 0;
