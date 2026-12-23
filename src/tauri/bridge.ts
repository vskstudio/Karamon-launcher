import { routes } from '../ipc/contract.ts';
import { bridgeRoutes } from '../preload/LauncherBridge.ts';
import { tauriChannels, type TauriGlobal } from './TauriChannels.ts';

const DRAGGED_AREA = '.titlebar, .home-header';

declare global {
  interface Window {
    __TAURI__: TauriGlobal & {
      window: { getCurrentWindow: () => { startDragging: () => Promise<void> } };
    };
  }
}

const tauri = window.__TAURI__;

window.launcher = bridgeRoutes(routes, tauriChannels(tauri));

document.addEventListener('mousedown', ({ button, detail, target }) => {
  const dragged = target instanceof Element && target.closest(DRAGGED_AREA) && !target.closest('button');
  if (!dragged || button !== 0) return;
  if (detail === 2) window.launcher.maximize();
  else void tauri.window.getCurrentWindow().startDragging();
});
