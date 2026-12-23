import net from 'node:net';
import { KARAMON } from '../../../shared/Karamon.ts';
import { KARAMON_DEFAULT_PROFILE } from '../../shared/KaramonProfile.ts';

export interface SamplePlayer {
  name: string;
  id?: string;
}

export type PingResult =
  | {
      online: true;
      players: number;
      maxPlayers: number;
      motd: string;
      version: string;
      sample?: SamplePlayer[];
    }
  | { online: false };

class VarInt {
  static write(value: number): Buffer {
    const bytes: number[] = [];
    let rest = value;
    do {
      let b = rest & 0x7f;
      rest >>>= 7;
      if (rest !== 0) b |= 0x80;
      bytes.push(b);
    } while (rest !== 0);
    return Buffer.from(bytes);
  }

  static read(buf: Buffer, offset: number): { value: number; pos: number } {
    let value = 0;
    let shift = 0;
    let pos = offset;
    do {
      if (pos >= buf.length) throw new Error('Buffer underflow reading VarInt');
      const b = buf[pos++];
      value |= (b & 0x7f) << shift;
      shift += 7;
      if (!(b & 0x80)) break;
    } while (shift < 35);
    return { value, pos };
  }
}

interface MinecraftStatusJson {
  players?: { online?: number; max?: number; sample?: { name: string; id?: string }[] };
  description?: string | { text?: string };
  version?: { name?: string };
}

export class ServerPing {
  static readonly HANDSHAKE_NEXT_STATE = 1;
  static readonly STATUS_REQUEST = Buffer.from([0x01, 0x00]);

  private readonly protocolVersion: number;

  constructor(protocolVersion: number = KARAMON_DEFAULT_PROFILE.protocolVersion) {
    this.protocolVersion = protocolVersion;
  }

  ping(host: string, port: number = KARAMON.server.port, timeoutMs = 5000): Promise<PingResult> {
    return new Promise((resolve) => {
      const socket = new net.Socket();
      let resolved = false;
      const finish = (result: PingResult): void => {
        if (resolved) return;
        resolved = true;
        socket.destroy();
        resolve(result);
      };

      socket.setTimeout(timeoutMs);
      socket.on('timeout', () => finish({ online: false }));
      socket.on('error', () => finish({ online: false }));
      socket.on('close', () => finish({ online: false }));

      let buffer = Buffer.alloc(0);
      socket.on('data', (chunk: Buffer) => {
        buffer = Buffer.concat([buffer, chunk]);
        const status = this.statusOnceComplete(buffer);
        if (status) finish(status);
      });

      socket.connect(port, host, () => {
        socket.write(this.buildHandshake(host, port));
        socket.write(ServerPing.STATUS_REQUEST);
      });
    });
  }

  private buildHandshake(host: string, port: number): Buffer {
    const hostBuf = Buffer.from(host, 'utf8');
    const portBuf = Buffer.alloc(2);
    portBuf.writeUInt16BE(port);
    const payload = Buffer.concat([
      VarInt.write(0x00),
      VarInt.write(this.protocolVersion),
      VarInt.write(hostBuf.length),
      hostBuf,
      portBuf,
      VarInt.write(ServerPing.HANDSHAKE_NEXT_STATE),
    ]);
    return Buffer.concat([VarInt.write(payload.length), payload]);
  }

  private statusOnceComplete(buf: Buffer): PingResult | null {
    try {
      return this.decodeStatus(buf);
    } catch {
      return null;
    }
  }

  private decodeStatus(buf: Buffer): PingResult {
    const { value: pktLen, pos: pktStart } = VarInt.read(buf, 0);
    if (buf.length < pktStart + pktLen) throw new Error('Incomplete packet');

    const pkt = buf.subarray(pktStart, pktStart + pktLen);
    const { pos: idEnd } = VarInt.read(pkt, 0);
    const { value: strLen, pos: strStart } = VarInt.read(pkt, idEnd);
    if (strLen < 0 || strStart + strLen > pkt.length) throw new Error('Incomplete status string');
    const json = pkt.subarray(strStart, strStart + strLen).toString('utf8');
    const data = JSON.parse(json) as MinecraftStatusJson;

    const description = data.description;
    const motd = typeof description === 'string' ? description : (description?.text ?? '');

    return {
      online: true,
      players: data.players?.online ?? 0,
      maxPlayers: data.players?.max ?? 0,
      motd,
      version: data.version?.name ?? '',
      sample: data.players?.sample?.map((s) => ({ name: s.name, id: s.id })),
    };
  }
}
