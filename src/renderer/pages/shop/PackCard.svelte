<script lang="ts">
  import type { ShopOffer } from '../../../ipc/contract';
  import lumisArt from '../../assets/art/lumis.webp';
  import { bonusPercent } from '../../state/shop';
  import { PixelIcon } from '../../ui';
  import { formatNumber } from '../../util/format';
  import OfferArt from './OfferArt.svelte';
  import { packSubtitle } from './offerText';
  import { offerPricing } from './pricing';

  interface PackCardProps {
    offer: ShopOffer;
    first: boolean;
    best: boolean;
    disabled: boolean;
    onselect: (offer: ShopOffer) => void;
  }

  const { offer, first, best, disabled, onselect }: PackCardProps = $props();
  const detailsId = $props.id();
  const percent = $derived(bonusPercent(offer));
</script>

<button
  type="button"
  class="shop-pack surface"
  aria-label="{formatNumber(offer.lumis)} Lumis"
  aria-describedby={detailsId}
  {disabled}
  onclick={() => onselect(offer)}
>
  <span class="shop-pack__flags">
    {#if best}<span class="shop-pack__best">Meilleure offre</span>{/if}
    {#if percent > 0}<span class="shop-pack__bonus num">+{percent} %</span>{/if}
  </span>
  <OfferArt class="shop-pack__art" src={offer.image} fallback={lumisArt} />
  <span class="shop-pack__amount num">
    <PixelIcon name="lumis" size={18} />
    {formatNumber(offer.lumis)}
  </span>
  <span id={detailsId} class="shop-pack__details">
    <span class="shop-pack__subtitle">{packSubtitle(offer, first)}</span>
    <span class="shop-pack__price num">{offerPricing(offer).price}</span>
    {#if best}<span class="visually-hidden">Meilleure offre</span>{/if}
  </span>
</button>
