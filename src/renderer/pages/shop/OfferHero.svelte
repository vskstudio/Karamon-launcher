<script lang="ts">
  import type { ShopOffer } from '../../../ipc/contract';
  import lumisArt from '../../assets/art/lumis.webp';
  import passArt from '../../assets/art/offer-pass.webp';
  import OfferArt from './OfferArt.svelte';

  interface OfferHeroProps {
    offer: ShopOffer;
  }

  const { offer }: OfferHeroProps = $props();
</script>

{#if offer.kind === 'subscription'}
  <img class="shop-dialog__hero float pixelated" src={passArt} alt="" draggable="false" />
{:else}
  <OfferArt class="shop-dialog__hero float" src={offer.image} fallback={lumisArt} />
{/if}
