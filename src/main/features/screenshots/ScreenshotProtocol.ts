import { pathToFileURL } from 'node:url';
import { net, protocol } from 'electron/main';
import { nativeImage } from 'electron/common';
import type { GameInstance } from '../../shared/GameInstance.ts';
import { parseScreenshotUrl, SCREENSHOT_SCHEME } from './ScreenshotAddress.ts';
import type { Screenshots } from './Screenshots.ts';

const THUMBNAIL_SIZE = { width: 480, height: 300 };
const THUMBNAIL_QUALITY = 82;

export function declareScreenshotScheme(): void {
  protocol.registerSchemesAsPrivileged([{ scheme: SCREENSHOT_SCHEME, privileges: { standard: true, secure: true } }]);
}

export function serveScreenshots(screenshots: Screenshots, instance: () => GameInstance): void {
  protocol.handle(SCREENSHOT_SCHEME, async (request) => {
    const address = parseScreenshotUrl(request.url);
    if (!address) return new Response(null, { status: 400 });
    let file: string;
    try {
      file = screenshots.imageFile(instance(), address.name);
    } catch {
      return new Response(null, { status: 404 });
    }
    const thumbnail = address.rendition === 'thumbnail' ? await thumbnailOf(file) : null;
    return thumbnail ?? net.fetch(pathToFileURL(file).toString());
  });
}

async function thumbnailOf(file: string): Promise<Response | null> {
  try {
    const thumbnail = await nativeImage.createThumbnailFromPath(file, THUMBNAIL_SIZE);
    if (thumbnail.isEmpty()) return null;
    return new Response(new Uint8Array(thumbnail.toJPEG(THUMBNAIL_QUALITY)), { headers: { 'Content-Type': 'image/jpeg' } });
  } catch {
    return null;
  }
}
