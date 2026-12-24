export const GAME_CLIENTS = ['java', 'horizon'] as const;

export type GameClient = (typeof GAME_CLIENTS)[number];

export const HORIZON_PITCH = 'Horizon, c’est Minecraft conçu pour être plus rapide et plus léger.';
