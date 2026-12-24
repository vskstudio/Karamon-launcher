import { posix } from 'node:path';

const ACCESS = {
  shared: [],
  ipc: ['shared'],
  renderer: ['ipc', 'shared'],
  tauri: ['ipc', 'renderer', 'shared'],
} as const satisfies Record<string, readonly string[]>;

type Zone = keyof typeof ACCESS;

export interface CrossedBoundary {
  readonly from: Zone;
  readonly to: Zone;
}

function isZone(folder: string | undefined): folder is Zone {
  return folder !== undefined && Object.hasOwn(ACCESS, folder);
}

function zoneOf(file: string): Zone | null {
  const folder = /(?:^|\/)src\/([^/]+)\//.exec(file)?.[1];
  return isZone(folder) ? folder : null;
}

export function crossedBoundary(importer: string, specifier: string): CrossedBoundary | null {
  if (!specifier.startsWith('.')) return null;
  const from = zoneOf(importer);
  const to = zoneOf(posix.join(posix.dirname(importer), specifier));
  if (from === null || to === null || from === to) return null;
  const reachable: readonly string[] = ACCESS[from];
  return reachable.includes(to) ? null : { from, to };
}
