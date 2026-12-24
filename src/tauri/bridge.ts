import { routes } from '../ipc/contract.ts';
import { launcherBridge, type TauriGlobal } from './LauncherBridge.ts';

const DRAGGED_AREA = '.titlebar, .home-header';

declare global {
  interface Window {
    __TAURI__: TauriGlobal & {
      window: { getCurrentWindow: () => { startDragging: () => Promise<void> } };
    };
  }
}

const tauri = window.__TAURI__;

window.launcher = launcherBridge(routes, tauri);

document.addEventListener('mousedown', ({ button, detail, target }) => {
  const dragged = target instanceof Element && target.closest(DRAGGED_AREA) && !target.closest('button');
  if (!dragged || button !== 0) return;
  if (detail === 2) window.launcher.maximize();
  else void tauri.window.getCurrentWindow().startDragging();
});
