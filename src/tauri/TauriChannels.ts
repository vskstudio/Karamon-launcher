import type { IpcRendererChannels } from '../preload/LauncherBridge.ts';

export interface TauriGlobal {
  core: { invoke: (command: string, args: Record<string, unknown>) => Promise<unknown> };
  event: { listen: (event: string, listener: (event: { payload: unknown }) => void) => Promise<unknown> };
}

export function tauriChannels({ core, event }: TauriGlobal): IpcRendererChannels {
  const invoke = (channel: string, input?: unknown) => core.invoke('request', { channel, input: input ?? null });
  return {
    invoke,
    send: (channel) => void invoke(channel),
    on: (channel, listener) => event.listen(channel, (received) => listener(received, received.payload)),
  };
}
