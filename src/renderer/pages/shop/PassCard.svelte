<script lang="ts">
  import type { ShopOffer } from '../../../ipc/contract';
  import passArt from '../../assets/art/offer-pass.webp';
  import { openPortal } from '../../state/shop';
  import { Button, Glyph } from '../../ui';
  import { offerPricing } from './pricing';

  interface PassCardProps {
    offer: ShopOffer;
    canManage: boolean;
    disabled: boolean;
    onsubscribe: (offer: ShopOffer) => void;
  }

  const { offer, canManage, disabled, onsubscribe }: PassCardProps = $props();
  const titleId = $props.id();
  const pricing = $derived(offerPricing(offer));
</script>

<div class="shop-pass-frame">
  <section class="shop-pass surface" aria-labelledby={titleId}>
    <img class="shop-pass__art float pixelated" src={passArt} alt="" draggable="false" />
    <div class="shop-pass__body">
      <h2 id={titleId} class="shop-pass__title">{offer.name}</h2>
      <p class="shop-pass__price num">
        {pricing.price}{pricing.cadence}<span class="shop-pass__terms">sans engagement</span>
      </p>
      {#if offer.features.length > 0}
        <ul class="shop-pass__perks">
          {#each offer.features as perk (perk)}
            <li>
              <Glyph name="check" size={16} />
              <span>{perk}</span>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="shop-pass__description">{offer.description}</p>
      {/if}
    </div>
    <div class="shop-pass__actions">
      <Button variant="primary" size="lg" full {disabled} onclick={() => onsubscribe(offer)}>S’abonner</Button>
      {#if pricing.note}<p class="shop-pass__note">{pricing.note}</p>{/if}
      {#if canManage}
        <Button variant="ghost" size="sm" glyph="external" onclick={() => void openPortal()}>Gérer ou résilier mon abonnement</Button>
      {/if}
    </div>
  </section>
</div>
