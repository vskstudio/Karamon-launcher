import fs from 'fs';
import { HttpStatusError, withNetworkRetries, type HttpClient } from '../../shared/HttpClient.ts';
import { inParallel } from '../../shared/InParallel.ts';
import { extractZipToDir, resolveInside } from '../../shared/ZipExtract.ts';
import { RuleEvaluator } from './RuleEvaluator.ts';
import type { MojangLibrary, MojangArtifact } from './VersionResolver.ts';

const PARALLEL_LIBRARIES = 8;

export interface DownloadProgress {
  (fraction: number, label: string): void;
}

interface LibraryTask {
  artifact: MojangArtifact;
  dest: string;
  label: string;
}

export class LibraryDownloader {
  constructor(private readonly http: HttpClient) {}

  classpath(libraries: MojangLibrary[], librariesDir: string): string[] {
    const ctx = RuleEvaluator.currentContext();
    const paths: string[] = [];
    const seen = new Set<string>();
    for (const lib of libraries) {
      if (!RuleEvaluator.evaluate(lib.rules, ctx)) continue;
      if (lib.natives) continue;
      const artifactPath = LibraryDownloader.artifactPath(lib);
      if (!artifactPath) continue;
      const abs = resolveInside(librariesDir, artifactPath, lib.name);
      if (seen.has(abs)) continue;
      seen.add(abs);
      paths.push(abs);
    }
    return paths;
  }

  files(libraries: MojangLibrary[], librariesDir: string): string[] {
    return [...this.classpath(libraries, librariesDir), ...LibraryDownloader.tasks(libraries, librariesDir).map((task) => task.dest)];
  }

  private static tasks(libraries: MojangLibrary[], librariesDir: string): LibraryTask[] {
    const ctx = RuleEvaluator.currentContext();
    const tasks: LibraryTask[] = [];

    for (const lib of libraries) {
      if (!RuleEvaluator.evaluate(lib.rules, ctx)) continue;
      const main = lib.downloads?.artifact;
      if (main?.path && main.url) {
        tasks.push({
          artifact: main,
          dest: resolveInside(librariesDir, main.path, lib.name),
          label: lib.name,
        });
      } else if (lib.url && !lib.natives) {
        const derived = LibraryDownloader.deriveFromName(lib.name, lib.url);
        if (derived) {
          tasks.push({
            artifact: derived.artifact,
            dest: resolveInside(librariesDir, derived.relPath, lib.name),
            label: lib.name,
          });
        }
      }
      const nativeKey = lib.natives?.[ctx.osName];
      if (nativeKey && lib.downloads?.classifiers?.[nativeKey]) {
        const classifier = lib.downloads.classifiers[nativeKey];
        if (classifier.path) {
          tasks.push({
            artifact: classifier,
            dest: resolveInside(librariesDir, classifier.path, lib.name),
            label: `${lib.name} (natives)`,
          });
        }
      }
    }
    return tasks;
  }

  async downloadAll(
    libraries: MojangLibrary[],
    librariesDir: string,
    onProgress?: DownloadProgress,
  ): Promise<void> {
    const tasks = [...new Map(LibraryDownloader.tasks(libraries, librariesDir).map((task) => [task.dest, task])).values()];
    let done = 0;
    await inParallel(tasks, PARALLEL_LIBRARIES, async (task) => {
      await this.downloadOne(task);
      onProgress?.(++done / tasks.length, task.label);
    });
    onProgress?.(1, 'Librairies prêtes');
  }

  private async downloadOne({ artifact, dest, label }: LibraryTask): Promise<void> {
    if (!artifact.sha1 && fs.existsSync(dest)) return;
    await this.http.download(artifact.url, dest, {
      expectedSha1: artifact.sha1 || (await this.fetchSidecarSha1(artifact.url)),
      ...(artifact.size > 0 ? { expectedSize: artifact.size } : {}),
      label,
    });
  }

  private async fetchSidecarSha1(url: string): Promise<string> {
    try {
      const text = await withNetworkRetries(() => this.http.getText(`${url}.sha1`));
      return text.trim().match(/^[0-9a-f]{40}/i)?.[0] ?? '';
    } catch (e) {
      if (e instanceof HttpStatusError && e.status === 404) return '';
      throw e;
    }
  }

  async extractNatives(
    libraries: MojangLibrary[],
    librariesDir: string,
    nativesDir: string,
  ): Promise<void> {
    fs.mkdirSync(nativesDir, { recursive: true });
    const ctx = RuleEvaluator.currentContext();
    for (const lib of libraries) {
      if (!RuleEvaluator.evaluate(lib.rules, ctx)) continue;
      const nativeKey = lib.natives?.[ctx.osName];
      if (!nativeKey) continue;
      const classifier = lib.downloads?.classifiers?.[nativeKey];
      if (!classifier?.path) continue;
      const jarPath = resolveInside(librariesDir, classifier.path, lib.name);
      if (!fs.existsSync(jarPath)) continue;
      const exclude = lib.extract?.exclude ?? ['META-INF/'];
      await extractZipToDir(jarPath, nativesDir, { exclude });
    }
  }

  private static artifactPath(lib: MojangLibrary): string | null {
    if (lib.downloads?.artifact?.path) return lib.downloads.artifact.path;
    return LibraryDownloader.relPathFromName(lib.name);
  }

  private static relPathFromName(name: string): string | null {
    const parts = name.split(':');
    if (parts.length < 3) return null;
    const [group, artifact, version, classifier] = parts;
    const groupPath = group.replace(/\./g, '/');
    const fileName = classifier
      ? `${artifact}-${version}-${classifier}.jar`
      : `${artifact}-${version}.jar`;
    return `${groupPath}/${artifact}/${version}/${fileName}`;
  }

  private static deriveFromName(
    name: string,
    baseUrl: string,
  ): { artifact: MojangArtifact; relPath: string } | null {
    const relPath = LibraryDownloader.relPathFromName(name);
    if (!relPath) return null;
    const url = baseUrl.endsWith('/') ? baseUrl + relPath : `${baseUrl}/${relPath}`;
    return { artifact: { url, sha1: '', size: 0, path: relPath }, relPath };
  }
}
