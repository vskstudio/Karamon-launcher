import path from 'node:path';
import { app } from 'electron/main';
import { KaramonApp } from './KaramonApp.ts';
import { SingleInstance } from './SingleInstance.ts';
import { declareScreenshotScheme } from './features/screenshots/ScreenshotProtocol.ts';
import { TokenStore } from './features/auth/TokenStore.ts';

const distDir = __dirname;
const assetsDir = path.join(distDir, '..', 'assets');

const instanceLock = SingleInstance.claim(app);
if (instanceLock) {
  TokenStore.preferLinuxSecretService();
  declareScreenshotScheme();
  new KaramonApp(distDir, assetsDir).start(instanceLock);
}
