import type { AppConfig, LauncherApi, MinecraftProfile, PlayStats, ScreenshotEntry } from '../../../src/ipc/contract';
import type { ShopOffer, WikiGroup, WikiPage } from '../../../src/ipc/contract';
import { jvmPresets } from '../../../src/renderer/pages/settings/jvmPresets';
import contenu from './contenu-public.json';
import skin from './skin-demo.png';

const { offers, portalUrl, wiki, pages } = contenu as unknown as {
  offers: ShopOffer[];
  portalUrl: string | null;
  wiki: WikiGroup[];
  pages: Record<string, WikiPage>;
};

const etat = new URLSearchParams(window.location.search).get('etat');
const vide = etat === 'vide';
const MO = 1024 * 1024;
const JOUR = 86_400_000;
const DOSSIER = '~/.karamon';
const wait = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));
const ilYA = (jours: number) => Date.now() - jours * JOUR;

let config: AppConfig = {
  mcGameDir: '',
  memoryMb: 12288,
  secondInstanceMemoryMb: 6144,
  javaPath: '',
  jvmArgs: jvmPresets[0]?.args ?? '',
  closeLauncherOnGameStart: false,
  devMode: false,
  graphicsPreset: 'full',
  potatoHintDismissed: true,
  memorySizedToMachine: true,
  disableSodium: false,
  autoSendReports: false,
  server: { host: 'play.karamon.fr', port: 25565 },
};

let accounts: MinecraftProfile[] = vide
  ? []
  : [
      { id: 'demo-1', name: 'Dresseur', kind: 'offline' },
      { id: 'demo-2', name: 'Dresseur_2', kind: 'offline' },
    ];
let active: MinecraftProfile | null = accounts[0] ?? null;
const session = () => ({ active, accounts });

let stats: PlayStats = vide
  ? { totalPlayMs: 0, sessions: 0, lastPlayedAt: null, firstPlayedAt: null }
  : { totalPlayMs: 41 * 3_600_000, sessions: 23, lastPlayedAt: ilYA(1), firstPlayedAt: ilYA(52) } as PlayStats;

const vues: [string, number][] = [
  ['spawn', 0],
  ['arenes', 0],
  ['aventure', 0],
  ['ile', 3],
  ['ressource', 3],
  ['backdrop_castle', 9],
];
let screenshots: ScreenshotEntry[] = vide
  ? []
  : vues.map(([name, jours], i) => ({
      name: `${name}.webp`,
      url: `../../../src/renderer/assets/art/${name}.webp`,
      size: (2 + i * 0.3) * MO,
      mtime: ilYA(jours) - i * 60_000,
    }));

let backups = vide
  ? []
  : [2, 11].map((jours, i) => ({
      name: `sauvegarde-demo-${i + 1}.zip`,
      path: `${DOSSIER}/backups/sauvegarde-demo-${i + 1}.zip`,
      size: (148 - i * 12) * MO,
      mtime: ilYA(jours),
    }));

let reports = vide
  ? []
  : [
      {
        name: 'crash-demo-client.txt',
        mtime: ilYA(6),
        size: 48_000,
        summary: 'Mémoire insuffisante (OOM)',
        excerpt: 'java.lang.OutOfMemoryError: Java heap space\n\tat rapport.de.demonstration(Exemple.java:1)',
      },
    ];

const mods = [
  ['Cobblemon-fabric-1.7.1+1.21.1.jar', 118],
  ['cloth-config-15.0.140-fabric.jar', 1.2],
  ['entityculling-fabric-1.7.4-mc1.21.jar', 0.4],
  ['fabric-api-0.116.7+1.21.1.jar', 2.3],
  ['ferritecore-7.0.2-fabric.jar', 0.1],
  ['iris-fabric-1.8.8+mc1.21.1.jar', 2.7],
  ['lithium-fabric-0.15.0+mc1.21.1.jar', 0.7],
  ['modmenu-11.0.3.jar', 0.9],
  ['sodium-fabric-0.6.13+mc1.21.1.jar', 1.3],
  ['voicechat-fabric-1.21.1-2.5.30.jar', 4.8],
  ['Xaeros_Minimap_25.2.6_Fabric_1.21.jar', 1.9],
].map(([name, mo]) => ({ name: name as string, size: (mo as number) * MO, disabled: name === 'entityculling-fabric-1.7.4-mc1.21.jar' }));

let progress: (value: number) => void = () => undefined;
async function advance() {
  for (let i = 0; i <= 20; i++) {
    progress(i / 20);
    await wait(120);
  }
}

const nothing = async () => undefined;
const demo: LauncherApi = {
  minimize: () => undefined,
  maximize: () => undefined,
  close: () => undefined,
  getConfig: async () => config,
  saveConfig: async (next) => (config = { ...config, ...next, server: { ...config.server, ...next.server } }),
  setupMinecraft: async () => ({ ok: true, details: 'aperçu de démonstration', path: DOSSIER }),
  play: nothing,
  syncMods: advance,
  repair: async () => {
    await advance();
    return { summary: 'Installation vérifiée, rien à réparer.', damaged: 0, configs: 0 };
  },
  pingServer: () => new Promise(() => undefined),
  openInstance: nothing,
  openData: nothing,
  exportLogs: async () => true,
  installUpdate: () => undefined,
  checkForUpdate: async () => ({ status: 'no-update', currentVersion: '2.0.11' }),
  listMods: async () => {
    if (etat === 'erreur') throw new Error('Le dossier des mods est illisible.');
    return { dir: `${DOSSIER}/mods`, mods: vide ? [] : mods };
  },
  systemInfo: async () => ({
    totalMemMb: 32768,
    freeMemMb: 18432,
    cpuCount: 12,
    platform: 'linux',
    arch: 'x64',
    appVersion: '2.0.11',
    lowEndReasons: [],
    potatoMemoryCapMb: null,
  }),
  listJava: async () => [{ path: `${DOSSIER}/java/bin/java`, version: '21.0.5', major: 21, vendor: 'Eclipse Adoptium' }],
  getStats: async () => stats,
  resetStats: async () => (stats = { totalPlayMs: 0, sessions: 0, lastPlayedAt: null, firstPlayedAt: null }),
  listScreenshots: async () => ({ dir: `${DOSSIER}/screenshots`, screenshots }),
  deleteScreenshot: async (name) => ({
    dir: `${DOSSIER}/screenshots`,
    screenshots: (screenshots = screenshots.filter((shot) => shot.name !== name)),
  }),
  openExternal: nothing,
  listCrashes: async () => ({ dir: `${DOSSIER}/crash-reports`, reports }),
  readCrash: async (name) => reports.find((report) => report.name === name)?.excerpt ?? '',
  deleteCrash: async (name) => ({ dir: `${DOSSIER}/crash-reports`, reports: (reports = reports.filter((report) => report.name !== name)) }),
  copyCrash: nothing,
  revealCrash: nothing,
  sendManualReport: async () => ({ ok: true }) as never,
  answerReportConsent: async () => ({ ok: true }) as never,
  createBackup: async () => {
    await wait(800);
    const entry = { name: `sauvegarde-demo-${Date.now()}.zip`, path: `${DOSSIER}/backups`, size: 150 * MO, mtime: Date.now() };
    backups = [entry, ...backups];
    return entry;
  },
  listBackups: async () => ({ dir: `${DOSSIER}/backups`, backups }),
  deleteBackup: async (name) => ({ dir: `${DOSSIER}/backups`, backups: (backups = backups.filter((entry) => entry.name !== name)) }),
  shopCatalog: async () => ({ offers: etat === 'erreur' ? [] : offers, portalUrl }),
  shopCheckout: async () => {
    await wait(1500);
    return { status: 'cancelled' };
  },
  shopPortal: nothing,
  wikiIndex: async () => (etat === 'erreur' ? [] : wiki),
  wikiPage: async (slug) => pages[slug] ?? null,
  packInfo: async () => ({ version: '0.9.18', minecraft: '1.21.1', loader: 'fabric', loaderVersion: '0.18.4', baseName: null, upToDate: true }),
  skinUrl: async (profile) => (profile.id === 'demo-1' ? skin : null),
  skinOfflineSet: nothing,
  skinOfflineReset: nothing,
  authLogin: async () => {
    throw new Error('Connexion Microsoft indisponible dans l’aperçu.');
  },
  authLoginOffline: async (name) => {
    active = { id: `demo-${name}`, name, kind: 'offline' };
    accounts = [...accounts, active];
    return active;
  },
  authCheckName: async () => 'free',
  authSwitch: async (id) => {
    active = accounts.find((account) => account.id === id) ?? active;
    return session();
  },
  authLogout: async () => {
    accounts = accounts.filter((account) => account !== active);
    active = accounts[0] ?? null;
    return session();
  },
  authGetSession: async () => session(),
  onStatus: () => () => undefined,
  onProgress: (listener) => {
    progress = listener;
    return () => undefined;
  },
  onGameState: () => () => undefined,
  onUpdateReady: () => () => undefined,
  onRepairOffer: () => () => undefined,
  onReportConsent: () => () => undefined,
};

window.launcher = demo;
