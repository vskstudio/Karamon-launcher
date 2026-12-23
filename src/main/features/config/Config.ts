import { JsonFile, UnreadableFileError, jsonObject, type UnreadableCause } from '../../shared/DurableFile.ts';
import { isGameClient, type GameClient } from '../../../shared/GameClient.ts';
import { isGraphicsPreset, type GraphicsPreset } from '../../../shared/GraphicsPreset.ts';
import { KARAMON } from '../../../shared/Karamon.ts';

export interface ServerInfo {
  host: string;
  port: number;
}

export interface AppConfig {
  mcGameDir: string;
  memoryMb: number;
  secondInstanceMemoryMb: number;
  javaPath: string;
  jvmArgs: string;
  closeLauncherOnGameStart: boolean;
  devMode: boolean;
  client: GameClient;
  graphicsPreset: GraphicsPreset;
  potatoHintDismissed: boolean;
  memorySizedToMachine: boolean;
  disableSodium: boolean;
  autoSendReports: boolean;
  server: ServerInfo;
}

export type AppConfigUpdate = Partial<Omit<AppConfig, 'server'>> & {
  server?: Partial<ServerInfo>;
};

interface LegacyConfigFields {
  potatoMode?: unknown;
}

const MAX_TEXT_LENGTH = 4096;
const MIN_MEMORY_MB = 512;
const MAX_MEMORY_MB = 1024 * 1024;
const MAX_PORT = 65535;

const DEFAULTS: AppConfig = Object.freeze({
  mcGameDir: '',
  memoryMb: KARAMON.defaultMemoryMb,
  secondInstanceMemoryMb: 6144,
  javaPath: '',
  jvmArgs: '',
  closeLauncherOnGameStart: false,
  devMode: false,
  client: 'java',
  graphicsPreset: 'full',
  potatoHintDismissed: false,
  memorySizedToMachine: false,
  disableSodium: false,
  autoSendReports: false,
  server: { ...KARAMON.server },
});

export class ConfigNotReadYetError extends Error {
  constructor() {
    super("Tes réglages sont illisibles pour l'instant (fichier verrouillé ?). Réessaie dans un instant.");
    this.name = 'ConfigNotReadYetError';
  }
}

export type ConfigLog = (message: string) => void;

export class Config {
  private readonly file: JsonFile<AppConfig>;
  private readonly log: ConfigLog;
  private data: AppConfig | null = null;
  private loadedFromDisk = false;
  private inaccessible = false;
  private createdFresh = false;

  constructor(filePath: string, log: ConfigLog) {
    this.file = new JsonFile(filePath, (raw) => Config.normalize(Config.merge(DEFAULTS, jsonObject(raw))), {
      whenUnreadable: 'set-aside',
    });
    this.log = log;
  }

  load(): this {
    this.readFromDisk();
    return this;
  }

  private readFromDisk(): AppConfig {
    const state = this.file.read();
    this.loadedFromDisk = state.kind !== 'unreadable';
    this.createdFresh = state.kind === 'missing';
    this.inaccessible = state.kind === 'unreadable' && state.cause === 'io';
    if (state.kind === 'unreadable') this.log(Config.unreadableMessage(this.file.path, state.cause, state.reason));
    const data = state.kind === 'read' ? state.value : Config.clone(DEFAULTS);
    this.data = data;
    return data;
  }

  get(): AppConfig {
    return Config.clone(this.current());
  }

  isFirstRun(): boolean {
    if (!this.data) this.load();
    return this.createdFresh;
  }

  getRead(): AppConfig {
    const current = this.get();
    if (this.inaccessible) throw new ConfigNotReadYetError();
    return current;
  }

  set(updates: AppConfigUpdate): void {
    const current = this.current();
    if (this.inaccessible) throw new ConfigNotReadYetError();
    const next = Config.apply(current, updates);
    this.save(next);
    this.data = next;
  }

  private current(): AppConfig {
    const known = this.data ?? this.readFromDisk();
    return this.loadedFromDisk ? known : this.rereadOver(known);
  }

  private rereadOver(known: AppConfig): AppConfig {
    const state = this.file.read();
    this.inaccessible = state.kind === 'unreadable' && state.cause === 'io';
    if (state.kind === 'unreadable') return known;
    const data = state.kind === 'read' ? state.value : known;
    this.data = data;
    this.loadedFromDisk = true;
    return data;
  }

  private save(next: AppConfig): void {
    try {
      const { keptUnreadableAs } = this.file.write(next);
      this.loadedFromDisk = true;
      if (keptUnreadableAs) this.log(`Config illisible gardée sous ${keptUnreadableAs}`);
    } catch (e) {
      if (!(e instanceof UnreadableFileError)) throw e;
      this.inaccessible = true;
      this.loadedFromDisk = false;
      this.log(`Config non enregistrée : ${e.message}`);
      throw new ConfigNotReadYetError();
    }
  }

  private static unreadableMessage(file: string, cause: UnreadableCause, reason: string): string {
    if (cause === 'io') {
      return `Config ${file} inaccessible (${reason}), réglages par défaut utilisés pour l'instant, le fichier sera relu dès que possible et tout enregistrement est refusé d'ici là`;
    }
    return `Config ${file} illisible (${reason}), réglages par défaut utilisés jusqu'au prochain enregistrement, qui gardera l'ancien fichier à côté`;
  }

  private static apply(base: AppConfig, updates: AppConfigUpdate): AppConfig {
    return Config.normalize(Config.merge(base, updates));
  }

  private static merge(base: AppConfig, raw: AppConfigUpdate): AppConfig {
    const updates: AppConfigUpdate = raw && typeof raw === 'object' ? raw : {};
    return {
      mcGameDir: Config.text(updates.mcGameDir, base.mcGameDir),
      memoryMb: Config.number(updates.memoryMb, base.memoryMb),
      secondInstanceMemoryMb: Config.number(updates.secondInstanceMemoryMb, base.secondInstanceMemoryMb),
      javaPath: Config.text(updates.javaPath, base.javaPath),
      jvmArgs: Config.text(updates.jvmArgs, base.jvmArgs),
      closeLauncherOnGameStart: Config.boolean(updates.closeLauncherOnGameStart, base.closeLauncherOnGameStart),
      devMode: Config.boolean(updates.devMode, base.devMode),
      client: isGameClient(updates.client) ? updates.client : base.client,
      graphicsPreset: Config.graphicsPreset(updates, base.graphicsPreset),
      potatoHintDismissed: Config.boolean(updates.potatoHintDismissed, base.potatoHintDismissed),
      memorySizedToMachine: Config.boolean(updates.memorySizedToMachine, base.memorySizedToMachine),
      disableSodium: Config.boolean(updates.disableSodium, base.disableSodium),
      autoSendReports: Config.boolean(updates.autoSendReports, base.autoSendReports),
      server: {
        host: Config.text(updates.server?.host, base.server.host),
        port: Config.number(updates.server?.port, base.server.port),
      },
    };
  }

  private static graphicsPreset(updates: AppConfigUpdate & LegacyConfigFields, fallback: GraphicsPreset): GraphicsPreset {
    if (isGraphicsPreset(updates.graphicsPreset)) return updates.graphicsPreset;
    if (updates.potatoMode === true) return 'light';
    return fallback;
  }

  private static text(value: unknown, fallback: string): string {
    return typeof value === 'string' ? value.slice(0, MAX_TEXT_LENGTH) : fallback;
  }

  private static number(value: unknown, fallback: number): number {
    return typeof value === 'number' && Number.isFinite(value) ? value : fallback;
  }

  private static boolean(value: unknown, fallback: boolean): boolean {
    return typeof value === 'boolean' ? value : fallback;
  }

  private static normalize(data: AppConfig): AppConfig {
    const host = data.server.host.trim();
    const port = Math.trunc(data.server.port);
    return {
      ...data,
      memoryMb: Config.memory(data.memoryMb, DEFAULTS.memoryMb),
      secondInstanceMemoryMb: Config.memory(data.secondInstanceMemoryMb, DEFAULTS.secondInstanceMemoryMb),
      server: {
        host: host || DEFAULTS.server.host,
        port: port > 0 && port <= MAX_PORT ? port : DEFAULTS.server.port,
      },
    };
  }

  private static memory(value: number, fallback: number): number {
    const mb = Math.trunc(value);
    return mb >= MIN_MEMORY_MB && mb <= MAX_MEMORY_MB ? mb : fallback;
  }

  private static clone<T>(o: T): T {
    return structuredClone(o);
  }
}
