import type { GameClient } from '../shared/GameClient.ts';
import type { GraphicsPreset } from '../shared/GraphicsPreset.ts';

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
