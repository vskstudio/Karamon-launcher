import { spawn } from 'node:child_process';
import { setTimeout as sleep } from 'node:timers/promises';

interface DevToolsTarget {
  type: string;
  url: string;
  webSocketDebuggerUrl: string;
}

interface DevToolsReply {
  id: number;
  result?: { exceptionDetails?: { text: string }; result?: { value?: unknown } };
}

interface PageState {
  title: string;
  hasPlay: boolean;
  images: { src: string; ok: boolean }[];
}

interface SyncOutcome {
  res?: { ok: boolean; error?: string };
  ms: number;
  lines: string[];
}

const exe = process.argv[2];
if (!exe) {
  console.error('usage: smoke-test.ts <executable>');
  process.exit(2);
}
const PORT = 9333;
const SYNC_REAL_PACK_TWICE = process.env.SMOKE_SYNC === '1';
const DEADLINE = Date.now() + (SYNC_REAL_PACK_TWICE ? 15 * 60_000 : 60_000);

const child = spawn(exe, ['--no-sandbox', `--remote-debugging-port=${PORT}`], {
  stdio: ['ignore', 'inherit', 'inherit'],
  env: { ...process.env, ELECTRON_ENABLE_LOGGING: '1' },
});
let exited: number | null = null;
child.on('error', (error) => fail(`lancement impossible: ${error.message}`));
child.on('exit', (code) => {
  exited = code ?? 1;
});

function fail(reason: string): never {
  console.error(`smoke-test: ${reason}`);
  child.kill('SIGKILL');
  process.exit(1);
}

async function devToolsTargets(): Promise<DevToolsTarget[]> {
  try {
    return (await (await fetch(`http://127.0.0.1:${PORT}/json`)).json()) as DevToolsTarget[];
  } catch {
    return [];
  }
}

async function findPage(): Promise<DevToolsTarget> {
  while (Date.now() < DEADLINE) {
    if (exited !== null) fail(`le launcher s'est arrêté (code ${exited})`);
    const page = (await devToolsTargets()).find((t) => t.type === 'page' && t.url.endsWith('/index.html'));
    if (page) return page;
    await sleep(500);
  }
  fail('aucune fenêtre index.html après 60 s');
}

function evaluate<T>(wsUrl: string, expression: string): Promise<T> {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(wsUrl);
    ws.onopen = () =>
      ws.send(JSON.stringify({ id: 1, method: 'Runtime.evaluate', params: { expression, returnByValue: true, awaitPromise: true } }));
    ws.onmessage = (ev) => {
      const msg = JSON.parse(String(ev.data)) as DevToolsReply;
      if (msg.id !== 1) return;
      ws.close();
      if (msg.result?.exceptionDetails) reject(new Error(msg.result.exceptionDetails.text));
      else resolve(msg.result?.result?.value as T);
    };
    ws.onerror = () => reject(new Error('websocket'));
  });
}

const CHECK = `(async () => {
  if (document.readyState !== 'complete') await new Promise((r) => addEventListener('load', r, { once: true }));
  const imgs = [...document.querySelectorAll('img[src]')].filter((i) => !i.src.startsWith('http'));
  await Promise.all(imgs.map((i) => i.decode().catch(() => {})));
  return {
    title: document.title,
    hasPlay: !!document.querySelector('button'),
    images: imgs.map((i) => ({ src: i.getAttribute('src'), ok: i.complete && i.naturalWidth > 0 })),
  };
})()`;

const page = await findPage();
await sleep(2000);
const state = await evaluate<PageState>(page.webSocketDebuggerUrl, CHECK).catch((e: unknown) => fail(`évaluation: ${String(e)}`));
console.log(JSON.stringify(state, null, 2));
const broken = state.images.filter((i) => !i.ok);
if (state.images.length === 0) fail('aucune image locale dans la page');
if (broken.length > 0) fail(`images non chargées: ${broken.map((i) => i.src).join(', ')}`);
if (!state.hasPlay) fail('page vide');

if (SYNC_REAL_PACK_TWICE) {
  const SYNC = `(async () => {
    const lines = [];
    window.launcher.onStatus((m) => lines.push(m));
    const t0 = Date.now();
    const res = await window.launcher.syncMods();
    await new Promise((r) => setTimeout(r, 300));
    return { res, ms: Date.now() - t0, lines: lines.filter((l) => !l.startsWith('+ ')) };
  })()`;
  for (const round of [1, 2]) {
    const out = await evaluate<SyncOutcome>(page.webSocketDebuggerUrl, SYNC).catch((e: unknown) => fail(`synchro ${round}: ${String(e)}`));
    console.log(`synchro ${round} (${(out.ms / 1000).toFixed(1)} s):`);
    for (const l of out.lines) console.log(`  ${l}`);
    if (!out.res?.ok) fail(`synchro ${round} en échec: ${out.res?.error}`);
    if (out.lines.some((l) => l.startsWith('Téléchargement partiel impossible'))) {
      fail(`synchro ${round}: retombée sur le téléchargement complet`);
    }
    if (round === 2 && !out.lines.some((l) => l.includes('déjà à jour') || l.includes('déjà installés'))) {
      fail('synchro 2: le pack aurait dû être à jour');
    }
  }
}

console.log('smoke-test: ok');
child.kill();
process.exit(0);
