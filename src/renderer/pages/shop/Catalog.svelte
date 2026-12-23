<script lang="ts">
  import type { ShopOffer } from '../../../ipc/contract';
  import { activeAccount } from '../../state/session';
  import { bestOfferId, checkoutPending, packOffers, passOffer, portalUrl } from '../../state/shop';
  import HowItWorks from './HowItWorks.svelte';
  import PackCard from './PackCard.svelte';
  import PassCard from './PassCard.svelte';
  import UnavailableCatalog from './UnavailableCatalog.svelte';

  interface CatalogProps {
    onselect: (offer: ShopOffer) => void;
  }

  const { onselect }: CatalogProps = $props();
  const packsTitleId = $props.id();
  const pass = $derived(passOffer.value);
  const packs = $derived(packOffers.value);
  const purchasesLocked = $derived(!activeAccount.value || checkoutPending.value);
</script>

{#if pass}
  <PassCard offer={pass} canManage={Boolean(portalUrl.value)} disabled={purchasesLocked} onsubscribe={onselect} />
{/if}
{#if packs.length > 0}
  <section class="shop__section" aria-labelledby={packsTitleId}>
    <div class="shop__divider">
      <span class="shop__divider-line" aria-hidden="true"></span>
      <h2 id={packsTitleId} class="ui-eyebrow">Packs de Lumis</h2>
      <span class="shop__divider-line" aria-hidden="true"></span>
    </div>
    <div class="shop__packs">
      {#each packs as offer, index (offer.id)}
        <PackCard {offer} first={index === 0} best={offer.id === bestOfferId.value} disabled={purchasesLocked} {onselect} />
      {/each}
    </div>
  </section>
{/if}
{#if pass || packs.length > 0}
  <HowItWorks />
{:else}
  <UnavailableCatalog failed={false} />
{/if}
