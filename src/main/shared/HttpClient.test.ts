import assert from 'node:assert/strict';
import { test } from 'node:test';
import crypto from 'node:crypto';
import fs from 'node:fs';
import https from 'node:https';
import type { IncomingMessage, ServerResponse } from 'node:http';
import type { AddressInfo } from 'node:net';
import os from 'node:os';
import path from 'node:path';
import tls from 'node:tls';
import {
  DigestMismatchError,
  HttpClient,
  HttpStatusError,
  InsecureUrlError,
  ResourceChangedError,
  TimeoutError,
  withNetworkRetries,
  withRefusalRetries,
} from './HttpClient.ts';
import { LOCALHOST_CERT, LOCALHOST_KEY } from './LocalhostCertificate.fixture.ts';
import { CorruptZipEntryError } from './ZipReader.ts';

const SERVED_BODY = Buffer.from('karamon runtime archive');

type Handler = (req: IncomingMessage, res: ServerResponse, origin: string) => void;

async function withServer(handler: Handler, run: (origin: string, dir: string) => Promise<void>): Promise<void> {
  const trustedBefore = tls.getCACertificates('default');
  tls.setDefaultCACertificates([...trustedBefore, LOCALHOST_CERT]);
  let origin = '';
  const server = https.createServer({ cert: LOCALHOST_CERT, key: LOCALHOST_KEY }, (req, res) => handler(req, res, origin));
  await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
  origin = `https://127.0.0.1:${(server.address() as AddressInfo).port}`;
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'karamon-http-'));
  try {
    await run(origin, dir);
  } finally {
    tls.setDefaultCACertificates(trustedBefore);
    server.closeAllConnections();
    server.close();
    fs.rmSync(dir, { recursive: true, force: true });
  }
}

const servingBody: Handler = (_req, res) => {
  res.writeHead(200, { 'Content-Length': SERVED_BODY.length });
  res.end(SERVED_BODY);
};

function rangedFile(current: () => { body: Buffer; etag: string }): Handler {
  return (req, res) => {
    const { body, etag } = current();
    const range = /^bytes=(\d+)-(\d+)$/.exec(req.headers.range ?? '');
    const ifRange = req.headers['if-range'];
    if (!range || (ifRange && ifRange !== etag)) {
      res.writeHead(200, { 'Content-Length': body.length, ETag: etag });
      res.end(body);
      return;
    }
    const start = Number(range[1]);
    const end = Math.min(Number(range[2]), body.length - 1);
    res.writeHead(206, {
      'Content-Length': end - start + 1,
      'Content-Range': `bytes ${start}-${end}/${body.length}`,
      ETag: etag,
    });
    res.end(body.subarray(start, end + 1));
  };
}

test('download keeps a file whose SHA256 matches', async () => {
  const sha256 = crypto.createHash('sha256').update(SERVED_BODY).digest('hex');
  await withServer(servingBody, async (origin, dir) => {
    const dest = path.join(dir, 'jre.tar.gz');
    await new HttpClient().download(`${origin}/jre.tar.gz`, dest, { expectedSha256: sha256.toUpperCase() });
    assert.deepEqual(fs.readFileSync(dest), SERVED_BODY);
  });
});

test('download refuses and leaves no file when the SHA256 or SHA1 does not match', async () => {
  const tamperedSha256 = crypto.createHash('sha256').update('another archive').digest('hex');
  const tamperedSha1 = crypto.createHash('sha1').update('another library').digest('hex');
  await withServer(servingBody, async (origin, dir) => {
    const dest = path.join(dir, 'jre.tar.gz');
    await assert.rejects(
      new HttpClient().download(`${origin}/jre.tar.gz`, dest, { expectedSha256: tamperedSha256, label: 'Java 21' }),
      (e: Error) =>
        e instanceof DigestMismatchError && e.message.startsWith(`SHA256 mismatch for Java 21: expected ${tamperedSha256}, got `),
    );
    await assert.rejects(new HttpClient().download(`${origin}/lib.jar`, dest, { expectedSha1: tamperedSha1 }), DigestMismatchError);
    assert.deepEqual(fs.readdirSync(dir), []);
  });
});

test('a large file is fetched in ranges and assembled byte for byte', async () => {
  const body = crypto.randomBytes(9 * 1024 * 1024);
  const seenIfRange = new Set<string | string[] | undefined>();
  const serve = rangedFile(() => ({ body, etag: '"v1"' }));
  await withServer(
    (req, res, origin) => {
      if (req.headers.range !== 'bytes=0-0') seenIfRange.add(req.headers['if-range']);
      serve(req, res, origin);
    },
    async (origin, dir) => {
      const dest = path.join(dir, 'mods.zip');
      await new HttpClient().download(`${origin}/mods.zip`, dest, { label: 'mods.zip' });
      assert.ok(fs.readFileSync(dest).equals(body));
      assert.deepEqual([...seenIfRange], ['"v1"']);
    },
  );
});

test('a large file republished during a ranged download fails instead of mixing both versions', async () => {
  const oldBody = Buffer.alloc(9 * 1024 * 1024, 1);
  const newBody = Buffer.alloc(9 * 1024 * 1024, 2);
  let probes = 0;
  const serve = rangedFile(() => (probes === 0 ? { body: oldBody, etag: '"v1"' } : { body: newBody, etag: '"v2"' }));
  await withServer(
    (req, res, origin) => {
      serve(req, res, origin);
      if (req.headers.range === 'bytes=0-0') probes++;
    },
    async (origin, dir) => {
      const dest = path.join(dir, 'mods.zip');
      await assert.rejects(new HttpClient().download(`${origin}/mods.zip`, dest, { label: 'mods.zip' }), ResourceChangedError);
      assert.deepEqual(fs.readdirSync(dir), []);
    },
  );
});

test('a server that ignores If-Range with an unchanged ETag falls back to a whole download', async () => {
  const body = crypto.randomBytes(9 * 1024 * 1024);
  const etag = '0x8DCB7A74F8D4DDF';
  const serveRanges = rangedFile(() => ({ body, etag }));
  await withServer(
    (req, res, origin) => {
      if (req.headers['if-range'] !== undefined || !req.headers.range) {
        res.writeHead(200, { 'Content-Length': body.length, ETag: etag });
        res.end(body);
        return;
      }
      serveRanges(req, res, origin);
    },
    async (origin, dir) => {
      const dest = path.join(dir, 'mods.zip');
      await new HttpClient().download(`${origin}/mods.zip`, dest, { label: 'mods.zip' });
      assert.ok(fs.readFileSync(dest).equals(body));
    },
  );
});

test('a digest-checked large file is fetched in ranges without If-Range', async () => {
  const body = crypto.randomBytes(9 * 1024 * 1024);
  const sha1 = crypto.createHash('sha1').update(body).digest('hex');
  const seenIfRange = new Set<string | string[] | undefined>();
  const rangedRequests: string[] = [];
  const serve = rangedFile(() => ({ body, etag: '"v1"' }));
  await withServer(
    (req, res, origin) => {
      if (req.headers.range !== 'bytes=0-0') {
        seenIfRange.add(req.headers['if-range']);
        rangedRequests.push(req.headers.range ?? '');
      }
      serve(req, res, origin);
    },
    async (origin, dir) => {
      const dest = path.join(dir, 'client.jar');
      await new HttpClient().download(`${origin}/client.jar`, dest, { expectedSha1: sha1, label: 'client.jar' });
      assert.ok(fs.readFileSync(dest).equals(body));
      assert.deepEqual([...seenIfRange], [undefined]);
      assert.ok(rangedRequests.every((range) => range.startsWith('bytes=')) && rangedRequests.length > 1);
    },
  );
});

test('redirects are followed over HTTPS only', async () => {
  await withServer(
    (req, res, origin) => {
      if (req.url === '/moved') {
        res.writeHead(302, { Location: `${origin}/pack.json` });
        res.end();
      } else if (req.url === '/downgrade') {
        res.writeHead(301, { Location: `${origin.replace('https:', 'http:')}/pack.json` });
        res.end();
      } else {
        res.writeHead(200);
        res.end('{"version":"0.5.2"}');
      }
    },
    async (origin) => {
      const http = new HttpClient();
      assert.deepEqual(await http.getJson(`${origin}/moved`), { version: '0.5.2' });
      await assert.rejects(http.getText(`${origin}/downgrade`), InsecureUrlError);
    },
  );
});

test('an error status is an HttpStatusError carrying the status', async () => {
  await withServer(
    (_req, res) => {
      res.writeHead(404);
      res.end();
    },
    async (origin) => {
      await assert.rejects(new HttpClient().getText(`${origin}/absent`), (e: Error) => e instanceof HttpStatusError && e.status === 404);
    },
  );
});

test('the idle timeout fires when bytes stop coming, the total timeout when they trickle forever', async () => {
  await withServer(
    (req, res) => {
      res.writeHead(200);
      res.write('a');
      if (req.url === '/trickle') {
        const timer = setInterval(() => res.write('a'), 20);
        res.on('close', () => clearInterval(timer));
      }
    },
    async (origin) => {
      const http = new HttpClient();
      await assert.rejects(
        http.get(`${origin}/stalled`, { idleTimeoutMs: 100 }),
        (e: Error) => e instanceof TimeoutError && e.kind === 'idle',
      );
      await assert.rejects(
        http.get(`${origin}/trickle`, { idleTimeoutMs: 1000, totalTimeoutMs: 200 }),
        (e: Error) => e instanceof TimeoutError && e.kind === 'total',
      );
    },
  );
});

test('requests carry the launcher version in their User-Agent', async () => {
  let userAgent: string | undefined;
  await withServer(
    (req, res) => {
      userAgent = req.headers['user-agent'];
      res.end();
    },
    async (origin) => {
      await new HttpClient({ appVersion: '2.1.0' }).get(`${origin}/`);
      assert.equal(userAgent, 'KaramonLauncher/2.1.0');
    },
  );
});

test('postJson sends the JSON body with its UTF-8 length and returns error statuses without throwing', async () => {
  const received: { method?: string; type?: string; body?: string }[] = [];
  await withServer(
    (req, res) => {
      const chunks: Buffer[] = [];
      req.on('data', (chunk: Buffer) => chunks.push(chunk));
      req.on('end', () => {
        received.push({ method: req.method, type: req.headers['content-type'], body: Buffer.concat(chunks).toString('utf8') });
        res.writeHead(409, { 'Content-Type': 'application/json' });
        res.end('{"error":"player_changed"}');
      });
    },
    async (origin) => {
      const response = await new HttpClient().postJson(`${origin}/api/shop/checkout`, { username: 'Élodie', accept_terms: true });
      assert.equal(response.status, 409);
      assert.equal(response.body.toString('utf8'), '{"error":"player_changed"}');
      assert.deepEqual(received, [{ method: 'POST', type: 'application/json', body: '{"username":"Élodie","accept_terms":true}' }]);
    },
  );
});

function refusal(status: number, retryAfter?: string): HttpStatusError {
  return new HttpStatusError(status, 'https://x/pack.zip', retryAfter ? { 'retry-after': retryAfter } : {});
}

function failingThen(errors: Error[]) {
  const waits: number[] = [];
  let calls = 0;
  const run = async () => {
    const error = errors[calls++];
    if (error) throw error;
    return 'reçu';
  };
  const wait = async (ms: number) => waits.push(ms);
  return { run, wait, waits, calls: () => calls };
}

test('un refus temporaire est retenté en respectant Retry-After, dans la limite de 30 s', async () => {
  const flaky = failingThen([refusal(429, '5'), refusal(503, '3600'), refusal(500)]);
  assert.equal(await withNetworkRetries(flaky.run, undefined, flaky.wait), 'reçu');
  assert.deepEqual(flaky.waits, [5_000, 30_000, 4_000]);
});

test('une erreur qui se reproduira à chaque fois n’est pas retentée', async () => {
  const lasting = [
    refusal(404),
    new ResourceChangedError('pack.zip'),
    new CorruptZipEntryError('a.jar'),
    Object.assign(new Error('disque plein'), { code: 'ENOSPC' }),
  ];
  for (const error of lasting) {
    const broken = failingThen([error]);
    await assert.rejects(withNetworkRetries(broken.run, undefined, broken.wait), error);
    assert.equal(broken.calls(), 1);
  }
});

test('après quatre échecs, la dernière erreur remonte', async () => {
  const down = failingThen(Array.from({ length: 9 }, () => new Error('ECONNRESET')));
  await assert.rejects(withNetworkRetries(down.run, undefined, down.wait), /ECONNRESET/);
  assert.equal(down.calls(), 4);
});

test('une page de métadonnées ne retente que les refus du serveur, pas l’absence de réseau', async () => {
  const refused = failingThen([refusal(429)]);
  assert.equal(await withRefusalRetries(refused.run, refused.wait), 'reçu');
  const offline = failingThen([new Error('ENOTFOUND')]);
  await assert.rejects(withRefusalRetries(offline.run, offline.wait), /ENOTFOUND/);
  assert.equal(offline.calls(), 1);
});
