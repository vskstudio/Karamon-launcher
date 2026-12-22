import assert from 'node:assert/strict';
import { EventEmitter } from 'node:events';
import { test } from 'node:test';
import { watchWindowVisibility } from './WindowVisibility.ts';

class FakeWindow extends EventEmitter {
  visible = true;
  minimized = false;
  isVisible = () => this.visible;
  isMinimized = () => this.minimized;
}

function watched() {
  const window = new FakeWindow();
  const reports: boolean[] = [];
  watchWindowVisibility(window, (visible) => reports.push(visible));
  return { window, reports };
}

test('réduire la fenêtre la signale cachée, la restaurer la signale visible', () => {
  const { window, reports } = watched();
  window.minimized = true;
  window.emit('minimize');
  window.minimized = false;
  window.emit('restore');
  assert.deepEqual(reports, [false, true]);
});

test('une fenêtre agrandie puis réduite redevient visible même si seul maximize est émis', () => {
  const { window, reports } = watched();
  window.minimized = true;
  window.emit('minimize');
  window.minimized = false;
  window.emit('maximize');
  assert.deepEqual(reports, [false, true]);
});

test('une fenêtre masquée reste signalée cachée jusqu’à son retour', () => {
  const { window, reports } = watched();
  window.visible = false;
  window.emit('hide');
  window.minimized = true;
  window.visible = true;
  window.emit('show');
  window.minimized = false;
  window.emit('restore');
  assert.deepEqual(reports, [false, false, true]);
});
