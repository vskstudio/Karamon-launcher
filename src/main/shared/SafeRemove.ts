import fs from 'node:fs';
import path from 'node:path';

export type Removal = { kind: 'removed' } | { kind: 'absent' } | { kind: 'foreign' | 'failed'; reason: string };

export function removeInside(root: string, requested: string, expected: 'file' | 'folder' = 'file'): Removal {
  const target = path.resolve(requested);
  try {
    const stat = fs.lstatSync(target, { throwIfNoEntry: false });
    if (!stat) return { kind: 'absent' };
    if (stat.isSymbolicLink()) return { kind: 'foreign', reason: 'lien symbolique' };
    if (expected === 'file' ? !stat.isFile() : !stat.isDirectory()) return { kind: 'foreign', reason: 'remplacé par autre chose' };
    if (!isReallyInside(root, path.dirname(target))) return { kind: 'failed', reason: 'dossier redirigé hors de Karamon' };
    removeTree(target);
    return { kind: 'removed' };
  } catch (e) {
    return { kind: 'failed', reason: (e as Error).message };
  }
}
export function removeTree(target: string): void {
  const stat = fs.lstatSync(target, { throwIfNoEntry: false });
  if (!stat) return;
  if (!stat.isDirectory()) return fs.unlinkSync(target);
  for (const name of fs.readdirSync(target)) removeTree(path.join(target, name));
  fs.rmdirSync(target);
}

export function isReallyInside(root: string, dir: string): boolean {
  const relative = path.relative(fs.realpathSync(root), fs.realpathSync(dir));
  return relative !== '..' && !relative.startsWith(`..${path.sep}`) && !path.isAbsolute(relative);
}
