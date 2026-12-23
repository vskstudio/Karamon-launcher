import assert from 'node:assert/strict';
import { test } from 'node:test';
import { WindowOutbox } from './WindowOutbox.ts';

function recordingOutbox(): { outbox: WindowOutbox; sent: unknown[] } {
  const sent: unknown[] = [];
  return { outbox: new WindowOutbox((_channel, payload) => sent.push(payload)), sent };
}

test('un message envoyé pendant le chargement de la page arrive une fois la page prête, dans l’ordre', () => {
  const { outbox, sent } = recordingOutbox();
  outbox.push('status', 'un');
  outbox.push('status', 'deux');
  assert.deepEqual(sent, []);

  outbox.release();
  outbox.push('status', 'trois');

  assert.deepEqual(sent, ['un', 'deux', 'trois']);
});

test('quand la page se recharge, les messages attendent à nouveau', () => {
  const { outbox, sent } = recordingOutbox();
  outbox.release();
  outbox.hold();
  outbox.push('status', 'pendant');
  assert.deepEqual(sent, []);

  outbox.release();

  assert.deepEqual(sent, ['pendant']);
});

test('une page qui ne finit jamais de charger ne garde que les derniers messages', () => {
  const { outbox, sent } = recordingOutbox();
  for (let i = 0; i < 2000; i++) outbox.push('status', i);

  outbox.release();

  assert.equal(sent.length, 500);
  assert.equal(sent.at(-1), 1999);
});
