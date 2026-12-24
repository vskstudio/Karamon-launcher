import { expect, test } from 'bun:test';
import { offlineNameProblem } from './OfflineName.ts';

test('names of 3 to 16 letters, digits and underscores are valid', () => {
  for (const name of ['abc', 'Kara_42', '___', 'ABCDEFGHIJKLMNOP', 'x_Y_z_0', '123']) expect(offlineNameProblem(name)).toBeNull();
});

test('a refused name says what to change', () => {
  const problems = {
    '': 'Choisis un pseudo.',
    ab: 'Au moins 3 caractères.',
    ABCDEFGHIJKLMNOPQ: '16 caractères au plus.',
    'ma cro': 'Pas d’espace : lettres, chiffres et _ seulement.',
    'Kara\n': 'Pas d’espace : lettres, chiffres et _ seulement.',
    Élodie: 'Lettres sans accent, chiffres et _ seulement.',
    'kara-42': 'Lettres sans accent, chiffres et _ seulement.',
    名前名前: 'Lettres sans accent, chiffres et _ seulement.',
  };
  for (const [name, problem] of Object.entries(problems)) expect(offlineNameProblem(name)).toBe(problem);
});
