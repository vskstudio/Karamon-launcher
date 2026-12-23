import { ConfigNotReadYetError, type AppConfig, type Config } from '../config/Config.ts';
import { SessionEvidence } from '../crashes/SessionEvidence.ts';
import type { DiscordRpc } from '../discord/DiscordRpc.ts';
import { exitAdvice, exitLabel } from '../integrity/GameExit.ts';
import { repairSummary } from '../integrity/RepairSummary.ts';
import { AlreadyInGameError, GameRunningError } from '../minecraft/InstanceSession.ts';
import type { MinecraftLauncher } from '../minecraft/MinecraftLauncher.ts';
import type { ProgressEmitter, StatusEmitter } from '../modpack/ModpackSync.ts';
import type { PackManifest, RemotePack } from '../modpack/PackManifest.ts';
import type { ReportManager } from '../reports/ReportManager.ts';
import { failureSummary, failureTrigger } from '../reports/ReportTriggers.ts';
import type { PlayStats } from '../stats/PlayStats.ts';
import type { AutoUpdater } from '../updater/AutoUpdater.ts';
import type { GameKeepAlive } from '../../GameKeepAlive.ts';
import { readableError } from '../../shared/ReadableError.ts';

export interface GameState {
  running: boolean;
  opening: boolean;
  closedBecause: string | null;
}

export type PlayOutcome = { launched: true } | { launched: false; message: string };

const GAME_WINDOW_OPENS = 'Backend library: LWJGL';
const NOT_RUNNING: GameState = { running: false, opening: false, closedBecause: null };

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

export interface PlayEvents {
  consoleLine: (line: string) => void;
  gameState: (state: GameState) => void;
  repairOffer: (offer: RepairOffer) => void;
}

export interface PlayActionsOptions {
  config: Pick<Config, 'getRead'>;
  minecraft: MinecraftLauncher;
  packManifest: PackManifest;
  stats: PlayStats;
  discord: DiscordRpc;
  updater: AutoUpdater;
  reports: Pick<ReportManager, 'reportInBackground'>;
  events: PlayEvents;
  keepAlive: Pick<GameKeepAlive, 'gameStarted' | 'lastGameExited'>;
  status: StatusEmitter;
  progress: ProgressEmitter;
  log: (message: string) => void;
}

export class PlayActions {
  private readonly options: PlayActionsOptions;
  private state = NOT_RUNNING;

  constructor(options: PlayActionsOptions) {
    this.options = options;
  }

  announceState(): void {
    this.options.events.gameState(this.state);
  }

  async play(): Promise<PlayOutcome> {
    const { minecraft, packManifest, stats, discord, events, status, progress, reports } = this.options;
    const startedAt = Date.now();
    const cfg = this.readConfig();
    const wasRunning = minecraft.isRunning();
    const instance = minecraft.session(cfg).instance;
    const publishedPack = packManifest.latest();
    try {
      progress(0);
      await minecraft.launch(cfg, {
        onStatus: status,
        onProgress: progress,
        onLog: (line) => {
          events.consoleLine(line);
          if (this.state.opening && line.includes(GAME_WINDOW_OPENS))
            this.changeState({ running: true, opening: false, closedBecause: null });
        },
        onExit: (code, corruption, trigger) => {
          const crashSummary = trigger ? new SessionEvidence(instance, startedAt).crashSummary() : [];
          this.options.log(`Minecraft fermé (${exitLabel(code)})${corruption.length > 0 ? `, corruption: ${corruption.join(', ')}` : ''}`);
          if (minecraft.isRunning()) {
            this.changeState({ running: true, opening: false, closedBecause: null });
          } else {
            this.pauseBackgroundWork(false);
            stats.endSession();
            discord.setMenu();
            this.changeState({ ...NOT_RUNNING, closedBecause: trigger && exitAdvice(code, crashSummary) });
            this.options.keepAlive.lastGameExited({ crashed: trigger !== null || corruption.length > 0 });
          }
          events.consoleLine(code === 0 ? 'Minecraft fermé.' : `Minecraft fermé (${exitLabel(code)}).`);
          if (corruption.length > 0) void this.repairAfterCrash(corruption);
          if (trigger) {
            reports.reportInBackground(trigger, [`Sortie : ${exitLabel(code)}`, ...corruption, ...crashSummary], startedAt);
          }
        },
      });
      if (!minecraft.isRunning()) return { launched: true };
      if (!wasRunning) {
        stats.startSession();
        void this.recordInstalledPack(instance.dir, publishedPack);
      }
      discord.setPlaying();
      this.pauseBackgroundWork(true);
      this.changeState({ running: true, opening: true, closedBecause: null });
      status("Minecraft s'ouvre, ça peut prendre quelques minutes.");
      this.options.keepAlive.gameStarted(cfg.closeLauncherOnGameStart);
      return { launched: true };
    } catch (e) {
      progress(0);
      if (e instanceof AlreadyInGameError) {
        status(e.message);
        return { launched: false, message: e.message };
      }
      status(`Erreur: ${readableError(e)}`);
      if (!minecraft.isRunning()) this.changeState(NOT_RUNNING);
      reports.reportInBackground(failureTrigger(e), failureSummary(e), startedAt);
      throw e;
    }
  }

  async syncMods(): Promise<void> {
    const { minecraft, packManifest, status, progress, reports } = this.options;
    const startedAt = Date.now();
    const cfg = this.readConfig();
    const publishedPack = packManifest.latest();
    try {
      progress(0);
      await minecraft.syncOnly(cfg, status, progress);
      void this.recordInstalledPack(minecraft.session(cfg).instance.dir, publishedPack);
      progress(1);
    } catch (e) {
      const message = readableError(e);
      status(`Erreur de synchronisation: ${message}`);
      progress(0);
      if (!(e instanceof GameRunningError)) {
        reports.reportInBackground('sync_failed', ['Synchronisation du pack', message], startedAt);
      }
      throw new Error(message, { cause: e });
    }
  }

  async repair(): Promise<RepairDone> {
    const { minecraft, packManifest, status, progress } = this.options;
    const cfg = this.readConfig();
    try {
      progress(0);
      status("Réparation de l'installation : vérification complète...");
      const publishedPack = packManifest.latest();
      const report = await minecraft.repair(cfg, status, progress);
      void this.recordInstalledPack(minecraft.session(cfg).instance.dir, publishedPack);
      const damaged = report.damaged.length;
      const configs = report.configs.repaired.length;
      const summary = repairSummary(damaged, configs);
      progress(1);
      status(summary);
      return { summary, damaged, configs };
    } catch (e) {
      const message = readableError(e);
      status(`Erreur de réparation: ${message}`);
      progress(0);
      throw new Error(message, { cause: e });
    }
  }

  private readConfig(): AppConfig {
    try {
      return this.options.config.getRead();
    } catch (e) {
      if (e instanceof ConfigNotReadYetError) this.options.status(e.message);
      throw e;
    }
  }

  private async repairAfterCrash(reasons: string[]): Promise<void> {
    const { events } = this.options;
    events.consoleLine(`Le jeu a planté au démarrage sur des fichiers abîmés (${reasons.join(', ')}). Réparation automatique...`);
    const result: RepairResult = await this.repair().then(
      (done) => ({ ok: true as const, ...done }),
      (e: unknown) => ({ ok: false as const, error: (e as Error).message }),
    );
    events.repairOffer({ reasons, result });
  }

  private changeState(state: GameState): void {
    this.state = state;
    this.announceState();
  }

  private pauseBackgroundWork(paused: boolean): void {
    this.options.updater.setPaused(paused);
    this.options.discord.setPingPaused(paused);
  }

  private async recordInstalledPack(gameDir: string, publishedPack: Promise<RemotePack | null>): Promise<void> {
    const pack = await publishedPack;
    if (pack) this.options.packManifest.markInstalled(gameDir, pack.version);
  }
}
