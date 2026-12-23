import fs from 'node:fs';
import path from 'node:path';
import { playerFileIn } from '../../shared/PlayerFileName.ts';
import type { GameInstance } from '../../shared/GameInstance.ts';
import { screenshotUrl } from './ScreenshotAddress.ts';

export interface ScreenshotEntry {
  name: string;
  url: string;
  thumbnailUrl: string;
  size: number;
  mtime: number;
}

export interface ScreenshotsListResult {
  dir: string;
  screenshots: ScreenshotEntry[];
}

const IMAGE_EXTENSIONS = new Set(['.png', '.jpg', '.jpeg', '.webp']);

export class Screenshots {
  list(instance: GameInstance): ScreenshotsListResult {
    const dir = instance.screenshotsDir;
    if (!fs.existsSync(dir)) return { dir, screenshots: [] };

    const screenshots: ScreenshotEntry[] = [];
    for (const name of fs.readdirSync(dir)) {
      const image = this.statImage(path.join(dir, name));
      if (!image) continue;
      screenshots.push({
        name,
        url: screenshotUrl({ rendition: 'original', name }),
        thumbnailUrl: screenshotUrl({ rendition: 'thumbnail', name }),
        size: image.size,
        mtime: image.mtimeMs,
      });
    }
    screenshots.sort((a, b) => b.mtime - a.mtime);
    return { dir, screenshots };
  }

  delete(instance: GameInstance, name: string): ScreenshotsListResult {
    fs.rmSync(playerFileIn(instance.screenshotsDir, name), { force: true });
    return this.list(instance);
  }

  imageFile(instance: GameInstance, name: string): string {
    const file = playerFileIn(instance.screenshotsDir, name);
    if (!this.statImage(file)) throw new Error('Capture introuvable.');
    return file;
  }

  private statImage(file: string): fs.Stats | null {
    if (!IMAGE_EXTENSIONS.has(path.extname(file).toLowerCase())) return null;
    const stat = fs.lstatSync(file, { throwIfNoEntry: false });
    return stat?.isFile() ? stat : null;
  }
}
