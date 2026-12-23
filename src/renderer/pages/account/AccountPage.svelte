<script lang="ts">
  import { onMount } from 'svelte';
  import { accountKindLabel, openAccountsDialog } from '../../state/accounts';
  import { activeAccount } from '../../state/session';
  import { avatarFallbackOf, skinUrlOf } from '../../state/skins';
  import { refreshStats } from '../../state/stats';
  import { Button, EmptyState, Page, SkinFace } from '../../ui';
  import AccountsCard from './AccountsCard.svelte';
  import PlayTimeCard from './PlayTimeCard.svelte';
  import ShopCard from './ShopCard.svelte';
  import './account.css';

  const active = $derived(activeAccount.value);

  onMount(() => void refreshStats());
</script>

{#if active}
  <Page label="Compte" padded={false} class="account">
    <header class="account__hero">
      <div class="account__hero-content">
        <SkinFace skinUrl={skinUrlOf(active)} fallbackUrl={avatarFallbackOf(active)} size={84} ring />
        <div class="account__identity">
          <h1 class="account__name">{active.name}</h1>
          <p class="account__kind">{accountKindLabel(active.kind)}</p>
        </div>
        <Button onclick={() => openAccountsDialog()}>Changer de compte</Button>
      </div>
    </header>
    <div class="account__grid">
      <PlayTimeCard />
      <ShopCard />
      <AccountsCard />
    </div>
  </Page>
{:else}
  <Page label="Compte">
    <EmptyState pixel="profile" title="Aucun compte connecté">
      Connecte-toi pour jouer sur Karamon et retrouver ici ton temps de jeu et tes comptes.
      {#snippet actions()}
        <Button variant="primary" onclick={() => openAccountsDialog()}>Se connecter</Button>
      {/snippet}
    </EmptyState>
  </Page>
{/if}
