import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readFileSync } from 'fs';
import { tauriPage } from './tauri-page.mjs';

const read = (name) => readFileSync(new URL(`../${name}`, import.meta.url), 'utf8');

function policy(html) {
  const metas = [...html.matchAll(/http-equiv="Content-Security-Policy" content="([^"]+)"/g)];
  assert.equal(metas.length, 1);
  return metas[0][1].split('; ');
}

test('la page Tauri ajoute à la CSP d’Electron les seules adresses internes de Tauri', () => {
  const page = read('src/index.html');
  const electron = policy(page);
  const added = policy(tauriPage(page)).filter((directive) => !electron.includes(directive));

  assert.ok(electron.includes("default-src 'none'") && electron.includes("script-src 'self'"));
  assert.deepEqual(
    added.map((directive) => directive.split(' ').slice(0, 4).join(' ')),
    ["img-src 'self' http://karamon-shot.localhost data:", "connect-src 'self' ipc: http://ipc.localhost"],
  );
});

test('la CSP n’a pas de deuxième source dans la configuration de Tauri', () => {
  assert.equal(JSON.parse(read('src-tauri/tauri.conf.json')).app.security.csp, null);
});

test('une page sans la directive attendue arrête la construction', () => {
  assert.throws(() => tauriPage('<html></html>'), /introuvable/);
});
