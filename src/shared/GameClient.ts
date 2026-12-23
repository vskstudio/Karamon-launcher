export const GAME_CLIENTS = ['java', 'horizon'] as const;

export type GameClient = (typeof GAME_CLIENTS)[number];

export interface HorizonState {
  available: boolean;
  installed: boolean;
}

export const HORIZON_PITCH = 'Horizon, c’est Minecraft conçu pour être plus rapide et plus léger.';

export function isGameClient(value: unknown): value is GameClient {
  return typeof value === 'string' && (GAME_CLIENTS as readonly string[]).includes(value);
}
