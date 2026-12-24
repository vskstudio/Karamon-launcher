import { expect, test } from 'bun:test';
import { hideWhileSaving } from './hideWhileSaving.ts';

test('une suggestion refusée à l’enregistrement revient, avec le message de l’erreur', async () => {
  const suggestion = { value: { reasons: ['8 Go de RAM'] } as { reasons: string[] } | null };
  const outcome = await hideWhileSaving(suggestion, null, async () => {
    throw new Error("Tes réglages sont illisibles pour l'instant (fichier verrouillé ?). Réessaie dans un instant.");
  });
  expect(outcome).toEqual({
    ok: false,
    error: "Tes réglages sont illisibles pour l'instant (fichier verrouillé ?). Réessaie dans un instant.",
  });
  expect(suggestion.value).toEqual({ reasons: ['8 Go de RAM'] });
});

test('une suggestion enregistrée reste masquée', async () => {
  const suggestion = { value: { reasons: ['8 Go de RAM'] } as { reasons: string[] } | null };
  let hiddenDuringSave: unknown = 'pas appelé';
  const outcome = await hideWhileSaving(suggestion, null, async () => {
    hiddenDuringSave = suggestion.value;
  });
  expect(outcome).toEqual({ ok: true });
  expect(hiddenDuringSave).toBe(null);
  expect(suggestion.value).toBe(null);
});
