import type { ShopOffer } from '../../../ipc/contract';
import passArt from '../../assets/art/offer-pass.webp';
import { openPortal } from '../../state/shop';
import { Button, Glyph } from '../../ui';
import { offerPricing } from './pricing';

interface PassCardProps {
  offer: ShopOffer;
  canManage: boolean;
  disabled: boolean;
  onSubscribe: (offer: ShopOffer) => void;
}

export function PassCard({ offer, canManage, disabled, onSubscribe }: PassCardProps) {
  const pricing = offerPricing(offer);
  return (
    <div class="shop-pass-frame">
      <section class="shop-pass surface" aria-labelledby="shop-pass-title">
        <img class="shop-pass__art float pixelated" src={passArt} alt="" draggable={false} />
        <div class="shop-pass__body">
          <h2 id="shop-pass-title" class="shop-pass__title">
            {offer.name}
          </h2>
          <p class="shop-pass__price num">
            {pricing.price}
            {pricing.cadence}
            <span class="shop-pass__terms">sans engagement</span>
          </p>
          {offer.features.length > 0 ? (
            <ul class="shop-pass__perks">
              {offer.features.map((perk) => (
                <li key={perk}>
                  <Glyph name="check" size={16} />
                  <span>{perk}</span>
                </li>
              ))}
            </ul>
          ) : (
            <p class="shop-pass__description">{offer.description}</p>
          )}
        </div>
        <div class="shop-pass__actions">
          <Button variant="primary" size="lg" full disabled={disabled} onClick={() => onSubscribe(offer)}>
            S’abonner
          </Button>
          {pricing.note ? <p class="shop-pass__note">{pricing.note}</p> : null}
          {canManage ? (
            <Button variant="ghost" size="sm" glyph="external" onClick={() => void openPortal()}>
              Gérer ou résilier mon abonnement
            </Button>
          ) : null}
        </div>
      </section>
    </div>
  );
}
