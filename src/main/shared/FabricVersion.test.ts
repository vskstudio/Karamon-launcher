import assert from 'node:assert/strict';
import { test } from 'node:test';
import { parseFabricVersion } from './FabricVersion.ts';

test('seule une version stricte en trois nombres est acceptée avant d’entrer dans une URL ou un chemin', () => {
  for (const version of ['0.18.4', '0.19.5', '1.0.0']) assert.equal(parseFabricVersion(version), version);
  const refused = [
    '',
    '0.19',
    '0.19.5.1',
    ' 0.19.5',
    '0.19.5\n',
    '0.19.5/../..',
    '../../x',
    '0.19.5?x=1',
    '0.19.x',
    '٠.١.٢',
    '0.19.55555',
    0.19,
    null,
    {},
  ];
  for (const value of refused) assert.equal(parseFabricVersion(value), null, JSON.stringify(value));
});
