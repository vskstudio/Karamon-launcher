import assert from 'node:assert/strict';
import { test } from 'node:test';
import { firstRunGraphicsPreset, isGraphicsPreset } from './GraphicsPreset.ts';

test('a first install picks Léger on a modest PC and Équilibré otherwise', () => {
  assert.equal(firstRunGraphicsPreset(['8 Go de RAM']), 'light');
  assert.equal(firstRunGraphicsPreset([]), 'balanced');
});

test('only the three known presets are accepted', () => {
  for (const preset of ['light', 'balanced', 'full']) assert.ok(isGraphicsPreset(preset), preset);
  for (const value of ['potato', '', null, true, 1]) assert.ok(!isGraphicsPreset(value), String(value));
});
