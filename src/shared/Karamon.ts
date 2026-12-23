const WEBSITE_URL = 'https://karamon.fr';
const SERVER_PORT = 25565;
const JAVA_MAJOR = 21;

export const KARAMON = {
  websiteUrl: WEBSITE_URL,
  websiteHost: 'karamon.fr',
  server: { host: 'play.karamon.fr', port: SERVER_PORT },
  defaultServerPort: SERVER_PORT,
  shopUrl: `${WEBSITE_URL}/boutique`,
  termsUrl: `${WEBSITE_URL}/cgv`,
  wikiUrl: `${WEBSITE_URL}/wiki`,
  discordUrl: 'https://discord.gg/karamon',
  javaMajor: JAVA_MAJOR,
  defaultMemoryMb: 12288,
} as const;

export function serverAddress(server: { host: string; port: number }): string {
  return server.port === KARAMON.defaultServerPort ? server.host : `${server.host}:${server.port}`;
}

export const SKIN_MAX_BYTES_ACCEPTED_BY_KARAMON_MOD = 32 * 1024;
