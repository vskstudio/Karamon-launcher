import { join } from 'node:path';
import { app } from 'electron/main';
import { TokenStore } from '../src/main/features/auth/TokenStore.ts';

const SECRET = 'jeton-essai-karamon';
const PLAYER = { id: '00000000000000000000000000000000', name: 'Essai', kind: 'microsoft' } as const;

async function exchangeSecret(step: string | undefined, file: string | undefined): Promise<void> {
  if (!file || (step !== 'seal' && step !== 'open')) throw new Error('usage: electron electron-safe-storage.ts <seal|open> <auth.json>');
  const store = new TokenStore(file);
  if (step === 'seal') await store.save(SECRET, PLAYER);
  else if ((await store.refreshToken()) !== SECRET) throw new Error('Electron ne relit pas le jeton écrit par le launcher Rust');
  console.log(`✓ ${step}`);
}

async function exchangeOnceReady(): Promise<void> {
  await app.whenReady();
  try {
    await exchangeSecret(process.argv.at(-2), process.argv.at(-1));
    app.quit();
  } catch (cause) {
    console.error(cause);
    app.exit(1);
  }
}

app.setPath('userData', join(app.getPath('appData'), 'karamon-launcher'));
void exchangeOnceReady();
