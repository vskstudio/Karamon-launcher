import fs from 'fs';
import path from 'path';
import { PARKED_JAR_SUFFIX, type GameInstance } from '../../shared/GameInstance.ts';
import { isReallyInside, removeInside } from '../../shared/SafeRemove.ts';
import type { FileVerifier } from '../integrity/FileVerifier.ts';
import { readModId } from '../modtoggles/ModToggles.ts';
import { ASSET_GROUPS } from './PackDescription.ts';
import type { InstalledPack } from './InstalledPack.ts';

const MODS = 'mods/';
const DISABLED_MODS = 'mods/mods-disabled/';

export interface PackCleanup {
  instance: GameInstance;
  verifier: FileVerifier;
  previous: InstalledPack;
  next: InstalledPack;
  verified: boolean;
  isPackVersion(playerSettings: string): Promise<boolean>;
  onStatus(message: string): void;
}

export async function removeStaleFiles(cleanup: PackCleanup): Promise<string[]> {
  const { instance, verifier, previous, next, verified, isPackVersion, onStatus } = cleanup;
  const current = packPaths(next).map((rel) => rel.toLowerCase());
  const journal = new Set([...packPaths(previous), ...previous.stale]);
  const stale: string[] = [];
  for (const rel of new Set([...journal, ...verifier.untouchedFiles()])) {
    const place = placeOf(rel, next);
    if (!place || isCurrent(rel, current)) continue;
    const target = path.join(instance.dir, rel);
    if (!verified || !place.contentKnown) {
      if (!journal.has(rel) || !exists(target)) continue;
      const replaced = !verified && path.posix.dirname(rel) === 'mods' && rel.toLowerCase().endsWith('.jar');
      stale.push(replaced && setAside(instance, place.name) === null ? rel + PARKED_JAR_SUFFIX : rel);
      continue;
    }
    if (place.isPlayerSettings && exists(target) && !(await isPackVersion(target))) {
      onStatus(`Réglages du joueur conservés: ${place.name}`);
      continue;
    }
    const removal = removeInside(instance.dir, target, rel.endsWith('/') ? 'folder' : 'file');
    if (removal.kind === 'removed') onStatus(`${place.removedLabel}: ${place.name}`);
    if (removal.kind === 'foreign') onStatus(`Conservé (${removal.reason}): ${rel}`);
    if (removal.kind === 'failed') {
      stale.push(rel);
      onStatus(`Nettoyage reporté à la prochaine synchronisation: ${rel} (${removal.reason})`);
    }
  }
  return stale;
}

export function keepPlayerJars(instance: GameInstance, pack: InstalledPack, onStatus: (message: string) => void): void {
  const known = new Set([...packPaths(pack), ...pack.stale].map((rel) => rel.toLowerCase()));
  const added = jarsIn(instance.modsDir).filter((name) => !known.has((MODS + name).toLowerCase()));
  if (added.length === 0) return;
  const packIds = new Set((pack.jarNames ?? []).map((name) => readModId(path.join(instance.modsDir, name))));
  packIds.delete(null);
  for (const name of added) {
    const jar = path.join(instance.modsDir, name);
    if (!packIds.has(readModId(jar))) {
      onStatus(`Mod ajouté conservé: ${name}`);
      continue;
    }
    const failure = setAside(instance, name);
    onStatus(
      failure === null
        ? `Mod ajouté mis de côté, le pack contient déjà ce mod: ${name}${PARKED_JAR_SUFFIX}`
        : `Attention: ${name} fait doublon avec un mod du pack (${failure}).`,
    );
  }
}

// Deux jars du même mod peuvent empêcher Fabric de démarrer : on renomme sans rien supprimer.
function setAside(instance: GameInstance, name: string): string | null {
  const jar = path.join(instance.modsDir, name);
  try {
    if (!isReallyInside(instance.dir, instance.modsDir)) return 'dossier redirigé hors de Karamon';
    if (exists(jar + PARKED_JAR_SUFFIX)) return `${name}${PARKED_JAR_SUFFIX} existe déjà`;
    fs.renameSync(jar, jar + PARKED_JAR_SUFFIX);
    return null;
  } catch (e) {
    return (e as Error).message;
  }
}

function packPaths(pack: InstalledPack): string[] {
  return [
    ...(pack.jarNames ?? []).flatMap((name) => [MODS + name, MODS + name + PARKED_JAR_SUFFIX]),
    ...(pack.disabledJars ?? []).map((name) => DISABLED_MODS + name),
    ...ASSET_GROUPS.flatMap(({ id, pathPrefix }) => [
      ...(pack.groups[id].shipped ?? []).map((name) => pathPrefix + name),
      ...(pack.groups[id].folders ?? []).map((name) => `${pathPrefix}${name}/`),
    ]),
  ];
}

interface Place {
  name: string;
  removedLabel: string;
  contentKnown: boolean;
  isPlayerSettings: boolean;
}

function placeOf(rel: string, pack: InstalledPack): Place | null {
  if (rel.includes('\\') || path.posix.normalize(rel) !== rel) return null;
  const place = (prefix: string, removedLabel: string, contentKnown: boolean, isPlayerSettings = false): Place | null =>
    rel.length > prefix.length ? { name: rel.slice(prefix.length), removedLabel, contentKnown, isPlayerSettings } : null;
  if (rel.startsWith(DISABLED_MODS)) return place(DISABLED_MODS, 'Mod supprimé', pack.disabledJars !== undefined);
  if (rel.startsWith(MODS)) return place(MODS, 'Mod supprimé', pack.jarNames !== undefined);
  const group = ASSET_GROUPS.find(({ pathPrefix }) => rel.startsWith(pathPrefix));
  if (!group) return null;
  const { shipped, folders } = pack.groups[group.id];
  return place(group.pathPrefix, group.removedLabel, shipped !== undefined && folders !== undefined, group.isPlayerSettings(rel));
}

function isCurrent(rel: string, current: string[]): boolean {
  const lower = rel.toLowerCase();
  return current.some((kept) => kept === lower || (lower.endsWith('/') && kept.startsWith(lower)));
}

function jarsIn(dir: string): string[] {
  try {
    return fs.readdirSync(dir).filter((name) => name.toLowerCase().endsWith('.jar'));
  } catch {
    return [];
  }
}

function exists(target: string): boolean {
  try {
    return fs.lstatSync(target, { throwIfNoEntry: false }) !== undefined;
  } catch {
    return true;
  }
}
