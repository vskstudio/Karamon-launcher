import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { basename, join, resolve } from 'node:path';
import { isSignedBy } from './updater-signature.ts';

const MANIFEST_NAME = /^latest.*\.yml$/;
const RELEASE_CONFIG = join(import.meta.dirname, '..', 'src-tauri', 'tauri.release.conf.json');
const SIGNED_TARGETS = ['windows-x86_64', 'linux-x86_64'];
const REFERENCED_FILE = /^\s*(?:-\s*)?(?:url|path):\s*['"]?(.+?)['"]?\s*$/;

export function referencedFiles(manifest: string): string[] {
  return manifest
    .split(/\r?\n/)
    .map((line) => REFERENCED_FILE.exec(line)?.[1])
    .filter((name) => name !== undefined);
}

export function manifestProblems(dir: string): string[] {
  const names = readdirSync(dir).filter((name) => statSync(join(dir, name)).isFile());
  const published = new Set(names);
  const problems = names.filter((name) => /\s/.test(name)).map((name) => `« ${name} » contient un espace, GitHub le renommerait.`);

  const manifests = names.filter((name) => MANIFEST_NAME.test(name));
  if (manifests.length === 0) problems.push(`Aucun manifeste latest*.yml dans ${dir}.`);

  for (const manifest of manifests) {
    for (const file of referencedFiles(readFileSync(join(dir, manifest), 'utf8'))) {
      if (/\s/.test(file)) problems.push(`${manifest} référence « ${file} », qui contient un espace.`);
      else if (!published.has(file)) problems.push(`${manifest} référence « ${file} », absent des artefacts.`);
    }
  }
  return problems;
}

interface UpdaterManifest {
  platforms: Partial<Record<string, { url: string; signature: string }>>;
}

export function updaterProblems(dir: string, publicKey: string): string[] {
  const manifest = join(dir, 'latest.json');
  if (!existsSync(manifest)) return [`Aucun latest.json dans ${dir}.`];
  const { platforms } = JSON.parse(readFileSync(manifest, 'utf8')) as UpdaterManifest;
  return SIGNED_TARGETS.flatMap((target) => {
    const update = platforms[target];
    if (!update) return [`latest.json ne propose rien pour ${target}.`];
    const file = join(dir, basename(new URL(update.url).pathname));
    if (!existsSync(file)) return [`latest.json référence « ${basename(file)} », absent des artefacts.`];
    if (isSignedBy(publicKey, readFileSync(file), update.signature)) return [];
    return [`« ${basename(file)} » n'est pas signé par la clé que les launchers installés attendent.`];
  });
}

function releasePublicKey(): string {
  const config = JSON.parse(readFileSync(RELEASE_CONFIG, 'utf8')) as { plugins: { updater: { pubkey: string } } };
  return config.plugins.updater.pubkey;
}

if (import.meta.main) {
  const dir = process.argv[2];
  if (!dir || !existsSync(dir) || !statSync(dir).isDirectory()) {
    console.error('usage: bun scripts/verify-manifests.ts <dossier des artefacts>');
    process.exit(1);
  }
  const problems = [...manifestProblems(resolve(dir)), ...updaterProblems(resolve(dir), releasePublicKey())];
  if (problems.length > 0) {
    for (const problem of problems) console.error(`✗ ${problem}`);
    process.exit(1);
  }
  console.log('✓ Les manifestes pointent vers des fichiers publiés et signés.');
}
