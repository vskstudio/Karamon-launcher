import fs from 'node:fs';
import path from 'node:path';
import { isLeftoverAtomicTemp } from '../../shared/AtomicWrite.ts';
import type { Paths } from '../../shared/Paths.ts';
import { removeInside } from '../../shared/SafeRemove.ts';

const INSTALLED_VERSION = /^(fabric-loader-.+|\d+\.\d+(\.\d+)?)$/;
const LIBRARY_FILE = /\.jar(\.tmp)?$/i;
const ASSET_FOLDER = /^[0-9a-f]{2}$/;
const ASSET_FILE = /^[0-9a-f]{40}(\.tmp)?$/;
const JAVA_ARCHIVE = /^OpenJDK.*\.(zip|tar\.gz)(\.tmp)?$/i;

export interface NeededGameFiles {
  versions: string[];
  libraries: string[];
  assets: { index: string; hashes: string[] } | null;
}

export function removeUnusedGameFiles(paths: Paths, needed: NeededGameFiles, onStatus: (message: string) => void): void {
  let bytes = 0;
  const failures: string[] = [];
  const remove = (target: string, expected: 'file' | 'folder' = 'file'): void => {
    const size = sizeOf(target);
    const removal = removeInside(paths.dataDir, target, expected);
    if (removal.kind === 'removed') bytes += size;
    if (removal.kind === 'failed') failures.push(`${path.relative(paths.dataDir, target)} (${removal.reason})`);
  };

  const versions = new Set(needed.versions);
  for (const entry of entriesOf(paths.versionsDir)) {
    if (entry.isDirectory() && INSTALLED_VERSION.test(entry.name) && !versions.has(entry.name)) {
      remove(path.join(paths.versionsDir, entry.name), 'folder');
    }
  }

  const libraries = new Set(needed.libraries.map((file) => path.resolve(file).toLowerCase()));
  for (const file of filesUnder(path.resolve(paths.librariesDir))) {
    if (LIBRARY_FILE.test(file) && !libraries.has(file.toLowerCase())) remove(file);
  }

  if (needed.assets) {
    const hashes = new Set(needed.assets.hashes);
    const objectsDir = path.join(paths.assetsDir, 'objects');
    for (const folder of entriesOf(objectsDir)) {
      if (!folder.isDirectory() || !ASSET_FOLDER.test(folder.name)) continue;
      for (const { name } of entriesOf(path.join(objectsDir, folder.name))) {
        if (ASSET_FILE.test(name) && !hashes.has(name)) remove(path.join(objectsDir, folder.name, name));
      }
    }
    const indexesDir = path.join(paths.assetsDir, 'indexes');
    for (const { name } of entriesOf(indexesDir)) {
      if (name.endsWith('.json') && name !== `${needed.assets.index}.json`) remove(path.join(indexesDir, name));
    }
  }

  for (const { name } of entriesOf(paths.cacheDir)) if (JAVA_ARCHIVE.test(name)) remove(path.join(paths.cacheDir, name));
  for (const { name } of entriesOf(paths.backupsDir)) if (isLeftoverAtomicTemp(name)) remove(path.join(paths.backupsDir, name));

  if (bytes > 0) onStatus(`Anciens fichiers du jeu supprimés: ${Math.max(1, Math.round(bytes / (1024 * 1024)))} Mo libérés.`);
  if (failures.length > 0) {
    onStatus(`Nettoyage reporté au prochain lancement: ${failures.length} élément(s), dont ${failures[0]}.`);
  }
}

function entriesOf(dir: string): fs.Dirent[] {
  try {
    return fs.readdirSync(dir, { withFileTypes: true });
  } catch {
    return [];
  }
}

function filesUnder(dir: string): string[] {
  return entriesOf(dir).flatMap((entry) => {
    const target = path.join(dir, entry.name);
    if (entry.isDirectory()) return filesUnder(target);
    return entry.isFile() ? [target] : [];
  });
}

function sizeOf(target: string): number {
  try {
    const stat = fs.lstatSync(target);
    return stat.isDirectory() ? filesUnder(target).reduce((sum, file) => sum + fs.lstatSync(file).size, 0) : stat.size;
  } catch {
    return 0;
  }
}
