import { createHash } from 'node:crypto';
import { existsSync, readdirSync, readFileSync, writeFileSync, statSync } from 'node:fs';
import { join, extname, resolve } from 'node:path';

const INCLUDE_EXTS = new Set(['.exe', '.dmg', '.zip', '.AppImage', '.yml', '.blockmap']);

function fail(message: string): never {
  console.error(message);
  process.exit(1);
}

function hash(content: Buffer, algorithm: 'sha256' | 'sha512'): string {
  return createHash(algorithm).update(content).digest('hex');
}

function formatSize(bytes: number): string {
  if (bytes >= 1_048_576) return `${(bytes / 1_048_576).toFixed(2)} Mo`;
  if (bytes >= 1024) return `${(bytes / 1024).toFixed(2)} Ko`;
  return `${bytes} o`;
}

if (!process.argv[2]) fail('usage: bun scripts/checksums.ts <dossier des artefacts>');
const distDir = resolve(process.argv[2]);
if (!existsSync(distDir) || !statSync(distDir).isDirectory()) fail(`Dossier introuvable : ${distDir}`);

const files = readdirSync(distDir)
  .filter((name) => INCLUDE_EXTS.has(extname(name)) && statSync(join(distDir, name)).isFile())
  .sort();

if (files.length === 0) fail(`Aucun artefact trouvé dans ${distDir}`);

const lines = ['Karamon Launcher checksums', `Générés le : ${new Date().toISOString()}`, ''];

for (const name of files) {
  const content = readFileSync(join(distDir, name));
  lines.push(
    `${name} (${formatSize(content.length)})`,
    `   SHA256 : ${hash(content, 'sha256')}`,
    `   SHA512 : ${hash(content, 'sha512')}`,
    '',
  );
}

const out = join(distDir, 'checksums.txt');
writeFileSync(out, lines.join('\n'), 'utf8');
console.log(`✓ checksums.txt généré (${files.length} fichier(s))`);
for (const name of files) console.log(`  · ${name}`);
