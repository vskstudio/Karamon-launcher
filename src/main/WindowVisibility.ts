import type { EventEmitter } from 'node:events';

interface ObservableWindow extends EventEmitter {
  isVisible: () => boolean;
  isMinimized: () => boolean;
}

const VISIBILITY_EVENTS = ['minimize', 'restore', 'maximize', 'unmaximize', 'hide', 'show', 'focus'];

export function watchWindowVisibility(window: ObservableWindow, report: (visible: boolean) => void): void {
  for (const name of VISIBILITY_EVENTS) {
    window.on(name, () => report(window.isVisible() && !window.isMinimized()));
  }
}
