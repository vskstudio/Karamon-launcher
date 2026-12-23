import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { KARAMON } from '../src/shared/Karamon.ts';

const MAX_CHANGES = 8;
const PACK_JSON = join(import.meta.dirname, '..', 'content', 'pack.json');
const WRITTEN_NEWS_DIR = join(import.meta.dirname, '..', 'docs', 'releases');
const INTERNAL_SUBJECT = /^(?:Merge (?:pull request|branch)\b|Fusionne\b|Outillage : )/;

interface BundledPack {
  minecraft: string;
  loaderVersion: string;
  cdnBaseUrl: string;
}

function bundledPack(): BundledPack {
  return JSON.parse(readFileSync(PACK_JSON, 'utf8')) as BundledPack;
}

export function changesSince(subjects: readonly string[]): string[] {
  return subjects
    .map((subject) => subject.trim())
    .filter((subject) => subject && !INTERNAL_SUBJECT.test(subject))
    .slice(0, MAX_CHANGES);
}

export function releaseNews(version: string, subjects: readonly string[], writtenNewsDir = WRITTEN_NEWS_DIR): string {
  const writtenNews = join(writtenNewsDir, `${version}.md`);
  if (existsSync(writtenNews)) return readFileSync(writtenNews, 'utf8').trim();
  const changes = changesSince(subjects);
  return changes.length > 0 ? ['## Nouveautés', ...changes.map((change) => `- ${change}`)].join('\n') : '';
}

export function releaseNotes(version: string, news = '', pack = bundledPack()): string {
  const notes = news ? [news, ''] : [];
  notes.push(
    `Launcher officiel Karamon (Cobbleverse 1.7.42, Fabric ${pack.loaderVersion}, Minecraft ${pack.minecraft}).`,
    '',
    '## Windows',
    `Installe \`Karamon-Launcher-Setup-${version}.exe\`, connecte-toi, puis clique sur Jouer. Si SmartScreen prévient : Informations complémentaires, puis Exécuter quand même.`,
    '',
    '## macOS',
    "Ouvre le `.dmg` (arm64 Apple Silicon, x64 Intel). Apple ne connaît pas encore l'application : au premier lancement, passe par Réglages Système, Confidentialité et sécurité, Ouvrir quand même.",
    '',
    '## Linux',
    `Télécharge \`Karamon-Launcher-${version}.AppImage\`, rends-le exécutable (\`chmod +x\`) puis lance-le.`,
    '',
    `Java ${KARAMON.javaMajor} est détecté ou, s'il manque, installé automatiquement sur Windows, macOS et Linux. Le pack se synchronise depuis ${pack.cdnBaseUrl}.`,
  );
  return `${notes.join('\n')}\n`;
}

function git(args: string[]): string {
  try {
    return execFileSync('git', args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();
  } catch {
    return '';
  }
}

function commitSubjects(version: string): string[] {
  const previous = git(['tag', '-l', 'launcher-v*', '--sort=-v:refname'])
    .split('\n')
    .find((tag) => tag && tag !== `launcher-v${version}`);
  if (!previous) return [];
  const log = git(['log', `${previous}..HEAD`, '--no-merges', '--format=%s']);
  return log ? log.split('\n') : [];
}

if (import.meta.main) {
  const version = process.argv[2];
  if (!version) {
    console.error('usage: bun scripts/release-notes.ts <version>');
    process.exit(1);
  }
  process.stdout.write(releaseNotes(version, releaseNews(version, commitSubjects(version))));
}
