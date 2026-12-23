import { createHash } from 'crypto';
import { existsSync, readdirSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from 'fs';
import { join, resolve } from 'path';
import { fileURLToPath } from 'url';

const RELEASES = 'https://github.com/vskstudio/Karamon-launcher/releases/download';
const BUNDLES = [
  {
    built: /_x64-setup\.exe$/,
    name: (v) => `Karamon-Launcher-Setup-${v}.exe`,
    target: 'windows-x86_64',
    signed: true,
    manifest: 'latest.yml',
  },
  {
    built: /_amd64\.AppImage$/,
    name: (v) => `Karamon-Launcher-${v}.AppImage`,
    target: 'linux-x86_64',
    signed: true,
    manifest: 'latest-linux.yml',
  },
  {
    built: /_aarch64\.dmg$/,
    name: (v) => `Karamon-Launcher-${v}-arm64.dmg`,
    target: 'darwin-aarch64',
    signed: false,
    manifest: 'latest-mac.yml',
  },
  { built: /_x64\.dmg$/, name: (v) => `Karamon-Launcher-${v}-x64.dmg`, target: 'darwin-x86_64', signed: false, manifest: 'latest-mac.yml' },
];

function signatureOf(dir, built, version) {
  const file = join(dir, `${built}.sig`);
  if (!existsSync(file)) throw new Error(`${built} n'est pas signé.`);
  const signature = readFileSync(file, 'utf8').trim();
  const fields = Buffer.from(signature, 'base64')
    .toString('utf8')
    .split(/[\t\r\n]/);
  if (!fields.includes(`version:${version}`)) throw new Error(`${built} n'est pas signé pour la version ${version}.`);
  return signature;
}

function electronManifest(dir, version, date, names) {
  const files = names.map((name) => {
    const bytes = readFileSync(join(dir, name));
    return { name, sha512: createHash('sha512').update(bytes).digest('base64'), size: bytes.length };
  });
  return [
    `version: ${version}`,
    'files:',
    ...files.flatMap(({ name, sha512, size }) => [`  - url: ${name}`, `    sha512: ${sha512}`, `    size: ${size}`]),
    `path: ${files[0].name}`,
    `sha512: ${files[0].sha512}`,
    `releaseDate: '${date}'`,
    '',
  ].join('\n');
}

export function writeManifests(dir, version, date = new Date().toISOString()) {
  const present = readdirSync(dir);
  const bundles = BUNDLES.map((bundle) => {
    const built = present.find((name) => bundle.built.test(name) && name.includes(`_${version}_`));
    if (!built) throw new Error(`Aucun fichier ${bundle.target} pour la version ${version} dans ${dir}.`);
    return { ...bundle, built, name: bundle.name(version), signature: bundle.signed ? signatureOf(dir, built, version) : '' };
  });

  for (const { built, name } of bundles) {
    renameSync(join(dir, built), join(dir, name));
    rmSync(join(dir, `${built}.sig`), { force: true });
  }

  const platforms = Object.fromEntries(
    bundles.map(({ target, name, signature }) => [target, { url: `${RELEASES}/launcher-v${version}/${name}`, signature }]),
  );
  writeFileSync(join(dir, 'latest.json'), JSON.stringify({ version, pub_date: date, platforms }, null, 2) + '\n');
  for (const manifest of new Set(bundles.map((bundle) => bundle.manifest))) {
    const names = bundles.filter((bundle) => bundle.manifest === manifest).map((bundle) => bundle.name);
    writeFileSync(join(dir, manifest), electronManifest(dir, version, date, names));
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [dir, version] = process.argv.slice(2);
  if (!version || !existsSync(dir) || !statSync(dir).isDirectory()) {
    console.error('usage: bun scripts/update-manifests.mjs <dossier des artefacts> <version>');
    process.exit(1);
  }
  writeManifests(resolve(dir), version);
  console.log('✓ Manifestes écrits pour les launchers Electron et Tauri.');
}
