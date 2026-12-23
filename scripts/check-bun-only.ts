import { spawnSync } from 'node:child_process';
import path from 'node:path';

const FORBIDDEN: Readonly<Record<string, string>> = {
  'shebang node': '^#!.*[/ ]node( |$)',
  'appel npm, pnpm, yarn ou npx': '(^|[^a-z-])(npm|pnpm|yarn|npx) [a-z]',
  'action setup-node': 'actions/setup-node',
};
const ALLOWED = [':!*.md', ':!bun.lock', ':!scripts/check-bun-only.ts'];

let failed = false;
for (const [label, pattern] of Object.entries(FORBIDDEN)) {
  const search = spawnSync('git', ['grep', '-nIE', pattern, '--', '.', ...ALLOWED], {
    cwd: path.dirname(import.meta.dirname),
    encoding: 'utf8',
    windowsHide: true,
  });
  if (search.status === 1) {
    console.log(`Aucun ${label}`);
    continue;
  }
  failed = true;
  console.error(search.status === 0 ? `Interdit, ${label} :\n${search.stdout}` : search.stderr);
}
process.exitCode = failed ? 1 : 0;
