import { expect, test } from 'bun:test';
import { reportResultMessage } from './ReportMessages.ts';

test('un envoi réussi montre le code court', () => {
  expect(reportResultMessage({ status: 'sent', code: 'ab12cd34' })).toEqual({
    text: 'Rapport envoyé à l’équipe Karamon. Code : ab12cd34',
    tone: 'ok',
  });
});

test('hors ligne, le même code est montré avec l’attente du prochain lancement', () => {
  expect(reportResultMessage({ status: 'queued', code: 'ab12cd34' })).toEqual({
    text: 'Rapport prêt, il partira au prochain lancement du launcher. Code : ab12cd34',
    tone: 'info',
  });
});

test('un échec ou un refus ne montre rien au joueur', () => {
  expect(reportResultMessage({ status: 'failed', code: 'ab12cd34' })).toBe(null);
  expect(reportResultMessage({ status: 'failed' })).toBe(null);
  expect(reportResultMessage({ status: 'skipped', code: 'ab12cd34' })).toBe(null);
  expect(reportResultMessage({ status: 'sent' })).toBe(null);
});
