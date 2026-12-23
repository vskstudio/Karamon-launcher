export interface SetupResult {
  ok: boolean;
  details: string;
  path: string;
}

export interface HorizonState {
  available: boolean;
  installed: boolean;
}

export interface GameState {
  running: boolean;
  opening: boolean;
  closedBecause: string | null;
}

export type PlayOutcome = { launched: true } | { launched: false; message: string };

export interface RepairDone {
  summary: string;
  damaged: number;
  configs: number;
}

export type RepairResult = ({ ok: true } & RepairDone) | { ok: false; error: string };

export interface RepairOffer {
  reasons: string[];
  result: RepairResult;
}

export interface SamplePlayer {
  name: string;
  id?: string;
}

export type PingResult =
  | {
      online: true;
      players: number;
      maxPlayers: number;
      motd: string;
      version: string;
      sample?: SamplePlayer[];
    }
  | { online: false };

export type UpdateInstall = 'restart' | 'download';

export interface UpdateInfo {
  version: string;
  install: UpdateInstall;
}

export type UpdateCheckResult =
  | { status: 'no-update'; currentVersion: string }
  | { status: 'downloading'; version: string }
  | { status: 'downloaded'; version: string }
  | { status: 'available'; version: string }
  | { status: 'unsupported' };

export interface ModEntry {
  name: string;
  size: number;
  disabled?: boolean;
}

export interface ModsListResult {
  dir: string;
  mods: ModEntry[];
}

export interface PackInfo {
  version: string | null;
  minecraft: string;
  loader: string;
  loaderVersion: string;
  baseName: string | null;
  upToDate: boolean | null;
}

export interface SystemInfo {
  totalMemMb: number;
  freeMemMb: number;
  cpuCount: number;
  platform: string;
  arch: string;
  appVersion: string;
  lowEndReasons: string[];
  potatoMemoryCapMb: number | null;
}

export interface JavaCandidate {
  path: string;
  version: string;
  major: number;
  vendor: string;
}

export interface PlayStats {
  totalPlayMs: number;
  sessions: number;
  lastPlayedAt: number | null;
  firstPlayedAt: number | null;
}

export interface ScreenshotEntry {
  name: string;
  url: string;
  thumbnailUrl: string;
  size: number;
  mtime: number;
}

export interface ScreenshotsListResult {
  dir: string;
  screenshots: ScreenshotEntry[];
}

export interface CrashReport {
  name: string;
  mtime: number;
  size: number;
  summary: string;
  excerpt: string;
}

export interface CrashReportsListResult {
  dir: string;
  reports: CrashReport[];
}

export type ReportTrigger = 'crash_early' | 'crash' | 'sync_failed' | 'launch_failed' | 'manual';

export interface ReportSendResult {
  status: 'sent' | 'queued' | 'skipped' | 'failed';
  code?: string;
  autoSendNotSaved?: string;
}

export interface ReportConsentRequest {
  reportId: string;
  trigger: ReportTrigger;
  summary: string[];
}

export interface ReportConsentAnswer {
  reportId: string;
  send: boolean;
  always: boolean;
}

export interface BackupEntry {
  name: string;
  path: string;
  size: number;
  mtime: number;
}

export interface BackupListResult {
  dir: string;
  backups: BackupEntry[];
}

export type ShopOfferKind = 'pack' | 'subscription';

export interface ShopOffer {
  id: string;
  kind: ShopOfferKind;
  name: string;
  description: string;
  image: string;
  lumis: number;
  bonus: number;
  priceCents: number;
  currency: string;
  taxExclusive: boolean;
  features: string[];
}

export interface ShopCatalog {
  offers: ShopOffer[];
  portalUrl: string | null;
}

export type ShopCheckoutResult = { status: 'paid' } | { status: 'cancelled' };

export type WikiInline =
  | { kind: 'text'; text: string }
  | { kind: 'strong'; children: WikiInline[] }
  | { kind: 'em'; children: WikiInline[] }
  | { kind: 'code'; text: string }
  | { kind: 'link'; href: string; wikiSlug: string | null; children: WikiInline[] }
  | { kind: 'image'; src: string; alt: string };

export type WikiCalloutTone = 'note' | 'tip' | 'warning' | 'important';

export type WikiBlock =
  | { kind: 'heading'; level: 2 | 3; id: string; text: string }
  | { kind: 'paragraph'; content: WikiInline[] }
  | { kind: 'list'; ordered: boolean; items: WikiInline[][] }
  | { kind: 'callout'; tone: WikiCalloutTone; title: string; blocks: WikiBlock[] }
  | { kind: 'table'; head: WikiInline[][]; rows: WikiInline[][][] }
  | { kind: 'image'; src: string; alt: string };

export interface WikiPageRef {
  slug: string;
  title: string;
  icon: string;
}

export interface WikiGroup {
  name: string;
  pages: WikiPageRef[];
}

export interface WikiPage {
  slug: string;
  title: string;
  group: string;
  lede: string;
  icon: string;
  cover: string | null;
  blocks: WikiBlock[];
}

export type AccountKind = 'microsoft' | 'offline';

export interface MinecraftProfile {
  id: string;
  name: string;
  kind: AccountKind;
}

export interface AuthSessionResult {
  active: MinecraftProfile | null;
  accounts: MinecraftProfile[];
}

export type NameStatus = 'free' | 'taken' | 'unknown';

export type SkinModel = 'classic' | 'slim';

export interface OfflineSkinRequest {
  name: string;
  png: string;
  model: SkinModel;
}
