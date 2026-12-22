import assert from 'node:assert/strict';
import { test } from 'node:test';
import { isGameClient } from './GameClient.ts';

test('seuls Java et Horizon sont des clients connus', () => {
  for (const client of ['java', 'horizon']) assert.ok(isGameClient(client), client);
  for (const value of ['Horizon', '', null, true, 1]) assert.ok(!isGameClient(value), String(value));
});
