<script lang="ts">
  import { openAccountsDialog } from '../../state/accounts';
  import { accounts, activeAccount } from '../../state/session';
  import { skinUrlOf } from '../../state/skins';
  import { Button, EmptyState, Page } from '../../ui';
  import MicrosoftSkinView from './MicrosoftSkinView.svelte';
  import OfflineSkinEditor from './OfflineSkinEditor.svelte';
  import { followSkinImage } from './skinImage.svelte';
  import './skins.css';

  interface SkinsPageProps {
    param: string | null;
  }

  const { param }: SkinsPageProps = $props();
  const profile = $derived(accounts.value.find((account) => account.id === param) ?? activeAccount.value);
  const skin = followSkinImage(() => (profile ? skinUrlOf(profile) : null));
</script>

{#if profile}
  <Page label="Skins" scroll={false} padded={false} class="skins">
    {#if profile.kind === 'offline'}
      {#key profile.id}
        <OfflineSkinEditor {profile} current={skin.image} currentLoading={skin.loading} />
      {/key}
    {:else}
      <MicrosoftSkinView {profile} current={skin.image} currentLoading={skin.loading} />
    {/if}
  </Page>
{:else}
  <Page label="Skins">
    <EmptyState pixel="players" title="Aucun compte connecté">
      Connecte-toi pour voir ton skin et, avec un compte sans licence, en choisir un nouveau.
      {#snippet actions()}
        <Button variant="primary" onclick={() => openAccountsDialog()}>Se connecter</Button>
      {/snippet}
    </EmptyState>
  </Page>
{/if}
