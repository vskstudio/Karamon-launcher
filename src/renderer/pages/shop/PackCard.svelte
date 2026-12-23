<script lang="ts">
  import type { ShopOffer } from '../../../ipc/contract';
  import lumisArt from '../../assets/art/lumis.webp';
  import { bonusPercent } from '../../state/shop';
  import { Badge, cx, PixelIcon } from '../../ui';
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
  class={cx('shop-pack', 'surface', best && 'surface--accent', best && 'is-best')}
  aria-label="{formatNumber(offer.lumis)} Lumis"
  aria-describedby={detailsId}
  {disabled}
  onclick={() => onselect(offer)}
>
  {#if best}<Badge tone="gold" class="shop-pack__best">MEILLEURE OFFRE</Badge>{/if}
  {#if percent > 0}<Badge tone="lumis" class="shop-pack__bonus">+{percent} %</Badge>{/if}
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
