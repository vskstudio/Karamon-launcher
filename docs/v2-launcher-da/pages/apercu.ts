import './launcher-demo';
import { effect } from '@preact/signals';
import { location as current, navigate, type PageId } from '../../../src/renderer/state/navigation';
import { toggleConsole } from '../../../src/renderer/state/console';
import '../../../src/renderer/main';
import './theme.css';

const params = new URLSearchParams(window.location.search);
navigate((params.get('page') ?? 'settings') as PageId, params.get('param'));
if (params.has('console')) toggleConsole();

effect(() => {
  const { page, param } = current.value;
  if (page === 'home') window.location.href = '../index.html';
  else history.replaceState(null, '', `?${new URLSearchParams({ page, ...(param ? { param } : {}) })}`);
});
