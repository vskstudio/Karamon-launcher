import fs from 'fs';
import path from 'path';
import type { HttpClient } from '../../shared/HttpClient.ts';
import { inParallel } from '../../shared/InParallel.ts';
import type { MojangAssetIndex } from './VersionResolver.ts';
import { cachedJsonText, sha1Matches } from './CachedJson.ts';

const RESOURCES_BASE = 'https://resources.download.minecraft.net';
const CONCURRENCY = 16;

interface AssetIndex {
  objects: Record<string, { hash: string; size: number }>;
}

export class AssetDownloader {
  private readonly http: HttpClient;

  constructor(http: HttpClient) {
    this.http = http;
  }

  async download(
    index: MojangAssetIndex,
    assetsDir: string,
    onProgress?: (fraction: number, label: string) => void,
  ): Promise<string[]> {
    const indexPath = path.join(assetsDir, 'indexes', `${index.id}.json`);
    const indexText = await cachedJsonText(
      indexPath,
      (json, text) => !!json.objects && typeof json.objects === 'object' && sha1Matches(text, index.sha1),
      async () => {
        const text = await this.http.getText(index.url);
        if (!sha1Matches(text, index.sha1)) throw new Error(`Index des assets ${index.id} : empreinte SHA-1 invalide`);
        return text;
      },
    );

    const parsed = JSON.parse(indexText) as AssetIndex;
    const sizes = new Map(Object.values(parsed.objects).map((info) => [info.hash, info.size]));
    const objectsDir = path.join(assetsDir, 'objects');
    const total = sizes.size;
    let done = 0;

    await inParallel([...sizes], CONCURRENCY, async ([hash, size]) => {
      const sub = hash.substring(0, 2);
      const dest = path.join(objectsDir, sub, hash);
      if (fileSize(dest) !== size) {
        await this.http.download(`${RESOURCES_BASE}/${sub}/${hash}`, dest, { expectedSha1: hash, expectedSize: size });
      }
      done++;
      if (done % 25 === 0 || done === total) onProgress?.(done / total, `Assets ${done}/${total}`);
    });
    onProgress?.(1, 'Assets prêts');
    return [...sizes.keys()];
  }
}

function fileSize(file: string): number | null {
  return fs.statSync(file, { throwIfNoEntry: false })?.size ?? null;
}
