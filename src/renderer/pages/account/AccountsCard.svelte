<script lang="ts">
  import AccountRow from '../../features/accounts/AccountRow.svelte';
  import { openAccountsDialog, requestLogout, selectAccount } from '../../state/accounts';
  import { accounts, activeAccount } from '../../state/session';
  import { activeTask, isBusy, loginMicrosoft } from '../../state/tasks';
  import { Button, Panel, Tag } from '../../ui';

  const loggingIn = $derived(activeTask.value === 'login');
</script>

<Panel title="Comptes sur ce PC" class="account__card account__card--wide">
  <ul class="account__list" aria-label="Comptes sur ce PC">
    {#each accounts.value as profile (profile.id)}
      {const active = $derived(profile.id === activeAccount.value?.id)}
      <AccountRow {profile} {active}>
        {#snippet actions()}
          {#if active}
            <Tag tone="success">Actif</Tag>
            <Button size="sm" variant="ghost" onclick={() => requestLogout(profile)}>Se déconnecter</Button>
          {:else}
            <Button size="sm" onclick={() => void selectAccount(profile)}>Utiliser</Button>
          {/if}
        {/snippet}
      </AccountRow>
    {/each}
  </ul>
  <div class="account__add">
    <Button size="sm" glyph="plus" loading={loggingIn} disabled={isBusy.value && !loggingIn} onclick={() => void loginMicrosoft()}>
      Ajouter un compte Microsoft
    </Button>
    <Button size="sm" variant="ghost" pixel="profile" onclick={() => openAccountsDialog('offline')}>Compte sans licence</Button>
  </div>
</Panel>
