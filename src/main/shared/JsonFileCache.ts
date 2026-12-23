import path from 'node:path';
import { JsonFile } from './DurableFile.ts';

export class JsonFileCache {
  private readonly dir: string;

  constructor(dir: string) {
    this.dir = dir;
  }

  read(name: string): unknown {
    const state = this.fileFor(name).read();
    return state.kind === 'read' ? state.value : null;
  }

  write(name: string, value: unknown): void {
    try {
      this.fileFor(name).write(value);
    } catch {}
  }

  private fileFor(name: string): JsonFile<unknown> {
    return new JsonFile(path.join(this.dir, `${name}.json`), (raw) => raw, { whenUnreadable: 'replace', indented: false });
  }
}
