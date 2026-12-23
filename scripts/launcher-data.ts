import { homedir } from 'node:os';
import { join } from 'node:path';

function userDataRoot(): string {
  if (process.platform === 'darwin') return join(homedir(), 'Library', 'Application Support');
  if (process.platform === 'win32') return join(homedir(), 'AppData', 'Roaming');
  return process.env.XDG_CONFIG_HOME || join(homedir(), '.config');
}

export const DATA_DIR = join(userDataRoot(), '.karamon-launcher');
export const ACCOUNTS_FILE = join(DATA_DIR, 'accounts.json');
export const LAUNCHER_LOG = join(DATA_DIR, 'logs', 'launcher.log');
