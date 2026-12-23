const MOST_KEPT_WHILE_LOADING = 500;

export type SendToPage = (channel: string, payload: unknown) => void;

export class WindowOutbox {
  private readonly send: SendToPage;
  private waiting: { channel: string; payload: unknown }[] | null = [];

  constructor(send: SendToPage) {
    this.send = send;
  }

  push(channel: string, payload: unknown): void {
    if (!this.waiting) {
      this.send(channel, payload);
      return;
    }
    this.waiting.push({ channel, payload });
    if (this.waiting.length > MOST_KEPT_WHILE_LOADING) this.waiting.shift();
  }

  hold(): void {
    this.waiting ??= [];
  }

  release(): void {
    const waiting = this.waiting ?? [];
    this.waiting = null;
    for (const { channel, payload } of waiting) this.send(channel, payload);
  }
}
