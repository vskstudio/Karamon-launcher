import { event, invoke, send, type ApiOf } from './Route.ts';
import type { AppConfig, AppConfigUpdate } from './AppConfig.ts';
import type {
  SetupResult,
  HorizonState,
  GameState,
  PlayOutcome,
  RepairDone,
  RepairOffer,
  PingResult,
  UpdateInfo,
  UpdateCheckResult,
  ModsListResult,
  PackInfo,
  SystemInfo,
  JavaCandidate,
  PlayStats,
  ScreenshotsListResult,
  CrashReportsListResult,
  ReportSendResult,
  ReportConsentRequest,
  ReportConsentAnswer,
  BackupEntry,
  BackupListResult,
  ShopCatalog,
  ShopCheckoutResult,
  WikiGroup,
  WikiPage,
  MinecraftProfile,
  AuthSessionResult,
  NameStatus,
  OfflineSkinRequest,
} from './payloads.ts';

export type * from './AppConfig.ts';
export type * from './payloads.ts';

export const routes = {
  minimize: send('window:minimize'),
  maximize: send('window:maximize'),
  close: send('window:close'),

  getConfig: invoke('config:get').returns<AppConfig>(),
  saveConfig: invoke('config:set').takes<AppConfigUpdate>().returns<AppConfig>(),

  setupMinecraft: invoke('minecraft:setup').returns<SetupResult>(),

  play: invoke('launch:play').returns<PlayOutcome>(),
  playJava: invoke('launch:play-java').returns<PlayOutcome>(),
  horizonState: invoke('horizon:state').returns<HorizonState>(),
  repairHorizon: invoke('horizon:repair').returns<void>(),
  uninstallHorizon: invoke('horizon:uninstall').returns<void>(),
  syncMods: invoke('launch:sync-mods').returns<void>(),
  repair: invoke('launch:repair').returns<RepairDone>(),

  pingServer: invoke('server:ping').returns<PingResult>(),

  openInstance: invoke('folder:instance').returns<void>(),

  exportLogs: invoke('logs:export').takes<string>().returns<boolean>(),

  installUpdate: send('update:install'),
  checkForUpdate: invoke('update:check').returns<UpdateCheckResult>(),

  listMods: invoke('mods:list').returns<ModsListResult>(),
  systemInfo: invoke('system:info').returns<SystemInfo>(),
  listJava: invoke('java:list').returns<JavaCandidate[]>(),
  getStats: invoke('stats:get').returns<PlayStats>(),
  resetStats: invoke('stats:reset').returns<PlayStats>(),
  listScreenshots: invoke('screenshots:list').returns<ScreenshotsListResult>(),
  deleteScreenshot: invoke('screenshots:delete').takes<string>().returns<ScreenshotsListResult>(),
  copyScreenshot: invoke('screenshots:copy').takes<string>().returns<void>(),
  openExternal: invoke('shell:open-external').takes<string>().returns<void>(),
  listCrashes: invoke('crashes:list').returns<CrashReportsListResult>(),
  readCrash: invoke('crashes:read').takes<string>().returns<string>(),
  deleteCrash: invoke('crashes:delete').takes<string>().returns<CrashReportsListResult>(),
  copyCrash: invoke('crashes:copy').takes<string>().returns<void>(),
  revealCrash: invoke('crashes:reveal').takes<string>().returns<void>(),
  sendManualReport: invoke('reports:send-manual').returns<ReportSendResult>(),
  answerReportConsent: invoke('reports:consent').takes<ReportConsentAnswer>().returns<ReportSendResult>(),
  createBackup: invoke('backup:create').returns<BackupEntry>(),
  listBackups: invoke('backup:list').returns<BackupListResult>(),
  deleteBackup: invoke('backup:delete').takes<string>().returns<BackupListResult>(),

  shopCatalog: invoke('shop:offers').returns<ShopCatalog>(),
  shopCheckout: invoke('shop:checkout').takes<string>().returns<ShopCheckoutResult>(),
  shopPortal: invoke('shop:portal').returns<void>(),
  wikiIndex: invoke('wiki:index').returns<WikiGroup[]>(),
  wikiPage: invoke('wiki:page').takes<string>().returns<WikiPage | null>(),
  packInfo: invoke('pack:info').returns<PackInfo>(),
  skinUrl: invoke('skin:url').takes<MinecraftProfile>().returns<string | null>(),
  skinOfflineSet: invoke('skin:offline-set').takes<OfflineSkinRequest>().returns<void>(),
  skinOfflineReset: invoke('skin:offline-reset').takes<string>().returns<void>(),

  authLogin: invoke('auth:login').returns<MinecraftProfile>(),
  authLoginOffline: invoke('auth:login-offline').takes<string>().returns<MinecraftProfile>(),
  authCheckName: invoke('auth:check-name').takes<string>().returns<NameStatus>(),
  authSwitch: invoke('auth:switch').takes<string>().returns<AuthSessionResult>(),
  authLogout: invoke('auth:logout').returns<AuthSessionResult>(),
  authGetSession: invoke('auth:get-session').returns<AuthSessionResult>(),

  onWindowVisible: event<boolean>('window:visible'),
  onStatus: event<string>('status:update'),
  onProgress: event<number>('progress:update'),
  onGameState: event<GameState>('game:state'),
  onUpdateReady: event<UpdateInfo>('update:ready'),
  onHorizonCrashed: event<null>('horizon:crashed'),
  onRepairOffer: event<RepairOffer>('repair:offer'),
  onReportConsent: event<ReportConsentRequest>('reports:consent-request'),
};

export type LauncherApi = ApiOf<typeof routes>;
