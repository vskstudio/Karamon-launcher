export const SCREENSHOT_SCHEME = 'karamon-shot';

export type ScreenshotRendition = 'original' | 'thumbnail';

export interface ScreenshotAddress {
  rendition: ScreenshotRendition;
  name: string;
}

export function screenshotUrl({ rendition, name }: ScreenshotAddress): string {
  return `${SCREENSHOT_SCHEME}://${rendition}/${encodeURIComponent(name)}`;
}

export function parseScreenshotUrl(address: string): ScreenshotAddress | null {
  try {
    const { host, pathname } = new URL(address);
    if (host !== 'original' && host !== 'thumbnail') return null;
    return { rendition: host, name: decodeURIComponent(pathname.slice(1)) };
  } catch {
    return null;
  }
}
