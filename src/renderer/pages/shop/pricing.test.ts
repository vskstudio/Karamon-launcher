import { expect, test } from 'bun:test';
import type { ShopOffer } from '../../../ipc/contract.ts';
import { offerPricing } from './pricing.ts';

const offer = (over: Partial<ShopOffer>): ShopOffer => ({
  id: 'karamon_koins_100',
  kind: 'pack',
  name: '200 Lumis',
  description: '',
  image: '',
  lumis: 200,
  bonus: 0,
  priceCents: 199,
  currency: 'eur',
  taxExclusive: false,
  features: [],
  ...over,
});

const normalizeSpaces = (text: string) => text.replaceAll(/\s/g, ' ');

test('a pack priced with tax included shows its price as is, without a note', () => {
  const pricing = offerPricing(offer({}));
  expect(normalizeSpaces(pricing.price)).toBe('1,99 €');
  expect(pricing.cadence).toBe('');
  expect(pricing.note).toBe(null);
});

test('the Pass billed before tax shows the French price with tax and explains the price before tax', () => {
  const pricing = offerPricing(offer({ kind: 'subscription', priceCents: 500, taxExclusive: true }));
  expect(normalizeSpaces(pricing.price)).toBe('6,00 €');
  expect(pricing.cadence).toBe(' / mois');
  expect(normalizeSpaces(pricing.note ?? '')).toMatch(/^5,00 € HT \/ mois, soit 6,00 € TTC en France\./);
});
