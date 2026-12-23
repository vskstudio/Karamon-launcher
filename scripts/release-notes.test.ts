import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { changesSince, releaseNews, releaseNotes } from './release-notes.ts';

test('the notes open with the changes since the previous release', () => {
  const notes = releaseNotes('2.0.16', releaseNews('2.0.16', ['Add a home hero.', 'Fix the tooltip.']));
  assert.ok(notes.startsWith('## Nouveautés\n- Add a home hero.\n- Fix the tooltip.\n\n'));
  assert.match(notes, /Karamon-Launcher-Setup-2\.0\.16\.exe/);
});

test('a release without changes keeps only the install notes', () => {
  const notes = releaseNotes('2.0.16');
  assert.ok(!notes.includes('Nouveautés'));
  assert.ok(notes.startsWith('Launcher officiel Karamon'));
});

test('news written by hand for a version replace its commit list, and no other version sees them', () => {
  const dir = mkdtempSync(join(tmpdir(), 'karamon-news-'));
  try {
    writeFileSync(join(dir, '3.0.0.md'), '## Nouveautés\n\nRéécrit en Rust.\n');
    assert.equal(releaseNews('3.0.0', ['Fix the tooltip.'], dir), '## Nouveautés\n\nRéécrit en Rust.');
    assert.equal(releaseNews('3.0.1', ['Fix the tooltip.'], dir), '## Nouveautés\n- Fix the tooltip.');
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('merge commits, tooling and blank subjects are left out, and the list is capped', () => {
  const subjects = [
    'Merge pull request #2 from x/y',
    '  ',
    'Merge branch main',
    'Fusionne main dans v2',
    'Outillage : Bun 1.5',
    ...Array.from({ length: 12 }, (_, i) => `Change ${i}`),
  ];
  const changes = changesSince(subjects);
  assert.equal(changes.length, 8);
  assert.equal(changes[0], 'Change 0');
});
