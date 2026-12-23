import { BrowserWindow, screen } from 'electron/main';
import { shell } from 'electron/common';
import path from 'node:path';
import { routes } from '../ipc/contract.ts';
import type { EventRoute } from '../ipc/Route.ts';
import type { EventSink } from './ipc/IpcRouter.ts';
import { ASPECT_RATIO, initialWindowSize, interfaceScale, minimumWindowSize } from './shared/WindowSize.ts';
import { WindowOutbox } from './WindowOutbox.ts';
import { watchWindowVisibility } from './WindowVisibility.ts';

const MOST_RELOADS_AFTER_CRASH = 2;

export class WindowManager implements EventSink {
  private window: BrowserWindow | null = null;
  private outbox: WindowOutbox | null = null;
  private onLoaded: () => void = () => undefined;

  constructor(
    private readonly distDir: string,
    private readonly assetsDir: string,
  ) {}

  whenLoaded(listener: () => void): void {
    this.onLoaded = listener;
  }

  create(): BrowserWindow {
    const workArea = screen.getPrimaryDisplay().workAreaSize;
    const size = initialWindowSize(workArea);
    const min = minimumWindowSize(workArea);
    const zoom = interfaceScale(workArea);
    this.window = new BrowserWindow({
      width: size.width,
      height: size.height,
      minWidth: min.width,
      minHeight: min.height,
      frame: false,
      transparent: false,
      backgroundColor: '#0a0a0a',
      webPreferences: {
        preload: path.join(this.distDir, 'preload.cjs'),
        contextIsolation: true,
        nodeIntegration: false,
        sandbox: true,
      },
      icon: path.join(this.assetsDir, process.platform === 'win32' ? 'icon.ico' : 'ui/icon-256.png'),
      show: false,
    });

    this.window.setAspectRatio(ASPECT_RATIO);
    WindowManager.lockNavigation(this.window);
    const window = this.window;
    watchWindowVisibility(window, (visible) => this.emit(routes.onWindowVisible, visible));
    const outbox = new WindowOutbox((channel, payload) => window.webContents.send(channel, payload));
    this.outbox = outbox;
    window.webContents.on('did-finish-load', () => {
      window.webContents.setZoomFactor(zoom);
      outbox.release();
      this.onLoaded();
    });
    WindowManager.reloadAfterCrash(window, outbox);
    void this.window.loadFile(path.join(this.distDir, 'index.html'));
    this.window.once('ready-to-show', () => this.window?.show());
    this.window.on('closed', () => {
      this.window = null;
      this.outbox = null;
    });
    return this.window;
  }

  private static reloadAfterCrash(window: BrowserWindow, outbox: WindowOutbox): void {
    let reloads = 0;
    window.webContents.on('render-process-gone', (_event, { reason }) => {
      outbox.hold();
      if (reason === 'clean-exit' || reloads >= MOST_RELOADS_AFTER_CRASH) return;
      reloads++;
      window.webContents.reload();
    });
  }

  private static lockNavigation(window: BrowserWindow): void {
    window.webContents.setWindowOpenHandler(({ url }) => {
      if (/^https?:\/\//i.test(url)) void shell.openExternal(url);
      return { action: 'deny' };
    });
    window.webContents.on('will-navigate', (event, url) => {
      if (!url.startsWith('file://')) event.preventDefault();
    });
    window.webContents.on('will-attach-webview', (event) => event.preventDefault());
  }

  current(): BrowserWindow | null {
    return this.window;
  }

  private live(): BrowserWindow | null {
    return this.window && !this.window.isDestroyed() ? this.window : null;
  }

  minimize(): void {
    this.window?.minimize();
  }

  toggleMaximize(): void {
    if (!this.window) return;
    if (this.window.isMaximized()) this.window.unmaximize();
    else this.window.maximize();
  }

  close(): void {
    this.window?.close();
  }

  hide(): void {
    this.live()?.hide();
  }

  reveal(): void {
    const window = this.live();
    if (!window) {
      this.create();
      return;
    }
    if (window.isMinimized()) window.restore();
    window.show();
    window.focus();
  }

  emit<Payload>(route: EventRoute<Payload>, payload: NoInfer<Payload>): void {
    if (this.live()) this.outbox?.push(route.channel, payload);
  }
}
