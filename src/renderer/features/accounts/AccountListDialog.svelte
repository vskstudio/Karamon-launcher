<script lang="ts">
  import { accountsDialogView, closeAccountsDialog } from '../../state/accounts';
  import { accounts, activeAccount } from '../../state/session';
  import { activeTask, isBusy, loginMicrosoft } from '../../state/tasks';
  import { Button, Dialog } from '../../ui';
  import AccountListActions from './AccountListActions.svelte';
  import AccountRow from './AccountRow.svelte';
  import './accounts.css';

  const loggingIn = $derived(activeTask.value === 'login');

  async function startMicrosoftLogin(): Promise<void> {
    if (await loginMicrosoft()) closeAccountsDialog();
  }
</script>

<Dialog open onclose={closeAccountsDialog} title={activeAccount.value ? 'Comptes' : 'Se connecter'}>
  {#if accounts.value.length > 0}
    <ul class="accounts-dialog__list" aria-label="Comptes sur ce PC">
      {#each accounts.value as profile (profile.id)}
        {const active = $derived(profile.id === activeAccount.value?.id)}
        <AccountRow {profile} {active}>
          {#snippet actions()}<AccountListActions {profile} {active} />{/snippet}
        </AccountRow>
      {/each}
    </ul>
  {:else}
    <p class="accounts-dialog__intro">Connecte-toi pour jouer sur Karamon.</p>
  {/if}
  <div class="accounts-dialog__actions">
    <Button variant="primary" full loading={loggingIn} disabled={isBusy.value && !loggingIn} onclick={() => void startMicrosoftLogin()}>
      {loggingIn ? 'Connexion Microsoft en cours…' : 'Se connecter avec Microsoft'}
    </Button>
    <Button full pixel="profile" onclick={() => (accountsDialogView.value = 'offline')}>Jouer sans compte Microsoft</Button>
  </div>
</Dialog>
