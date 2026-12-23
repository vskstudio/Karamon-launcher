import path from 'node:path';

type Zone = 'shared' | 'ipc' | 'preload' | 'renderer' | 'tauri' | 'main/shared' | 'main/ipc' | 'main/features' | 'main';

interface ZoneAccess {
  readonly code: readonly Zone[];
  readonly types: readonly Zone[];
}

const EVERY_MAIN_ZONE: readonly Zone[] = ['main', 'main/features', 'main/ipc', 'main/shared'];

const ACCESS: Readonly<Record<Zone, ZoneAccess>> = {
  shared: { code: [], types: [] },
  ipc: { code: ['shared'], types: EVERY_MAIN_ZONE },
  preload: { code: ['ipc', 'shared'], types: [] },
  renderer: { code: ['ipc', 'shared'], types: [] },
  tauri: { code: ['ipc', 'preload', 'renderer', 'shared'], types: [] },
  'main/shared': { code: ['shared'], types: [] },
  'main/ipc': { code: ['ipc', 'shared', 'main/shared'], types: [] },
  'main/features': { code: ['ipc', 'shared', 'main/shared', 'main/ipc'], types: [] },
  main: { code: ['ipc', 'shared', ...EVERY_MAIN_ZONE], types: [] },
};

function zoneOf(file: string): Zone | null {
  const inSource = /(?:^|\/)src\/(.+)$/.exec(file)?.[1];
  if (inSource === undefined) return null;
  const [layer, folder] = inSource.split('/');
  if (layer === 'main') return folder === 'shared' || folder === 'ipc' || folder === 'features' ? `main/${folder}` : 'main';
  return layer === 'shared' || layer === 'ipc' || layer === 'preload' || layer === 'renderer' || layer === 'tauri' ? layer : null;
}

export interface CrossedBoundary {
  readonly from: Zone;
  readonly to: Zone;
}

export function crossedBoundary(importer: string, specifier: string, typeOnly: boolean): CrossedBoundary | null {
  if (!specifier.startsWith('.')) return null;
  const from = zoneOf(importer);
  const to = zoneOf(path.posix.join(path.posix.dirname(importer), specifier));
  if (from === null || to === null || from === to) return null;
  const { code, types } = ACCESS[from];
  return code.includes(to) || (typeOnly && types.includes(to)) ? null : { from, to };
}
