import fs from 'node:fs';
import path from 'node:path';

export function writeFileAtomic(requested: string, data: Buffer | string): void {
  fs.mkdirSync(path.dirname(requested), { recursive: true });
  const target = behindLinks(requested);
  const tmp = tempPathFor(target);
  try {
    const fd = fs.openSync(tmp, 'w');
    try {
      fs.writeFileSync(fd, data);
      fs.fsyncSync(fd);
    } finally {
      fs.closeSync(fd);
    }
    fs.renameSync(tmp, target);
  } catch (e) {
    fs.rmSync(tmp, { force: true });
    throw e;
  }
}

function behindLinks(file: string): string {
  try {
    return fs.realpathSync(file);
  } catch {
    return file;
  }
}

export function fsyncFile(filePath: string): void {
  const fd = fs.openSync(filePath, 'r+');
  try {
    fs.fsyncSync(fd);
  } finally {
    fs.closeSync(fd);
  }
}

let counter = 0;

export function tempPathFor(target: string): string {
  counter = (counter + 1) % 1_000_000;
  return path.join(path.dirname(target), `.${path.basename(target)}.${process.pid}-${counter}.karamon-tmp`);
}

export function isLeftoverAtomicTemp(name: string): boolean {
  const pid = /^\..+\.(\d+)-\d+\.karamon-tmp$/.exec(name)?.[1];
  return pid !== undefined && Number(pid) !== process.pid;
}
