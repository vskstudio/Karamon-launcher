import { clipboard, ClipboardItem } from 'electron/main';
import { nativeImage } from 'electron/common';
import { routes } from '../../../ipc/contract.ts';
import type { RouteRegistry } from '../../ipc/IpcRouter.ts';
import type { GameInstance } from '../../shared/GameInstance.ts';
import type { Screenshots } from './Screenshots.ts';

export function registerScreenshotRoutes(router: RouteRegistry, screenshots: Screenshots, instance: () => GameInstance): void {
  router.handle(routes.listScreenshots, () => screenshots.list(instance()));
  router.handle(routes.deleteScreenshot, (name) => screenshots.delete(instance(), name));
  router.handle(routes.copyScreenshot, async (name) => {
    const image = nativeImage.createFromPath(screenshots.imageFile(instance(), name));
    if (image.isEmpty()) throw new Error('Capture illisible.');
    await clipboard.write([new ClipboardItem({ 'image/png': new Blob([new Uint8Array(image.toPNG())]) })]);
  });
}
