import type { AnyRoute, ApiOf } from '../ipc/Route.ts';

export interface TauriGlobal {
  core: { invoke: (command: string, args: Record<string, unknown>) => Promise<unknown> };
  event: { listen: (event: string, listener: (event: { payload: unknown }) => void) => Promise<unknown> };
}

type Answer = { ok: true; value: unknown } | { ok: false; message: string };

const UNEXPECTED_FAILURE = 'Le launcher n’a pas pu traiter la demande. Redémarre-le si ça continue.';

export function launcherBridge<Routes extends Record<string, AnyRoute>>(routes: Routes, tauri: TauriGlobal): ApiOf<Routes> {
  const methods = Object.entries(routes).map(([name, route]) => [name, bridgeRoute(route, tauri)]);
  return Object.fromEntries(methods) as ApiOf<Routes>;
}

function bridgeRoute({ kind, channel }: AnyRoute, { core, event }: TauriGlobal): (argument?: unknown) => unknown {
  const request = (input?: unknown) => core.invoke('request', { channel, input: input ?? null });
  switch (kind) {
    case 'invoke':
      return async (input) => unwrap(await request(input).catch(unreachable));
    case 'send':
      return () => void request();
    case 'event':
      return (listener) => void event.listen(channel, ({ payload }) => (listener as (payload: unknown) => void)(payload));
  }
}

function unwrap(outcome: unknown): unknown {
  const answer = outcome as Answer;
  if (answer.ok) return answer.value;
  throw new Error(answer.message);
}

function unreachable(): never {
  throw new Error(UNEXPECTED_FAILURE);
}
