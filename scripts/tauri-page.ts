const TAURI_ORIGINS = {
  "connect-src 'self'": 'ipc: http://ipc.localhost',
  "img-src 'self'": 'http://karamon-shot.localhost',
};

export function tauriPage(page: string): string {
  return Object.entries(TAURI_ORIGINS).reduce((html, [directive, origins]) => {
    if (!html.includes(directive)) throw new Error(`build: ${directive} introuvable dans src/index.html.`);
    return html.replace(directive, `${directive} ${origins}`);
  }, page);
}
