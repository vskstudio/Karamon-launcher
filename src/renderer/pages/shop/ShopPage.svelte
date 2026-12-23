<script lang="ts">
  import { onMount } from 'svelte';
  import type { ShopOffer } from '../../../ipc/contract';
  import { KARAMON } from '../../../shared/Karamon';
  import { navigate } from '../../state/navigation';
  import { activeAccount, openAccounts } from '../../state/session';
  import { catalog, loadCatalog } from '../../state/shop';
  import { Banner, Button, Page, PageHeader } from '../../ui';
  import Catalog from './Catalog.svelte';
  import LoadingCatalog from './LoadingCatalog.svelte';
  import { openSiteShop } from './openSiteShop';
  import PurchaseDialog from './PurchaseDialog.svelte';
  import UnavailableCatalog from './UnavailableCatalog.svelte';
  import './shop.css';

  interface ShopPageProps {
    param: string | null;
  }

  const PASS_PARAM = 'pass';

  const { param }: ShopPageProps = $props();
  let selected = $state.raw<ShopOffer | null>(null);
  const shop = $derived(catalog.value);
  const account = $derived(activeAccount.value);

  onMount(() => void loadCatalog());

  $effect(() => {
    if (!param || shop.status !== 'ready' || !account) return;
    const target = shop.data.offers.find((offer) => offer.id === param || (param === PASS_PARAM && offer.kind === 'subscription'));
    if (target) selected = target;
    navigate('shop');
  });
</script>

<Page label="Boutique" class="shop">
  <PageHeader title="Lumis et avantages">
    {#snippet description()}
      {#if account}
        Livré sur <strong class="shop__player">{account.name}</strong> en quelques secondes, même si tu es en jeu.
      {:else}
        Connecte un compte pour acheter des Lumis depuis le launcher.
      {/if}
    {/snippet}
    {#snippet actions()}
      <Button variant="ghost" size="sm" glyph="external" onclick={openSiteShop}>{KARAMON.shopUrl.replace(/^https:\/\//, '')}</Button>
    {/snippet}
  </PageHeader>
  {#if !account}
    <Banner pixel="profile">
      Les Lumis sont livrés sur ton compte Minecraft. Connecte-toi pour pouvoir acheter.
      {#snippet actions()}
        <Button variant="primary" size="sm" onclick={openAccounts}>Se connecter</Button>
      {/snippet}
    </Banner>
  {/if}
  {#if shop.status === 'ready'}
    <Catalog onselect={(offer) => (selected = offer)} />
  {:else if shop.status === 'error'}
    <UnavailableCatalog failed />
  {:else}
    <LoadingCatalog />
  {/if}
  {#if selected}
    {#key selected.id}
      <PurchaseDialog offer={selected} onclose={() => (selected = null)} />
    {/key}
  {/if}
</Page>
