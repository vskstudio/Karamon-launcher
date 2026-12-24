<script lang="ts">
  import { accountsDialogView } from '../../state/accounts';
  import { accountsDialogOpen } from '../../state/session';
  import AccountListDialog from './AccountListDialog.svelte';
  import LogoutConfirmDialog from './LogoutConfirmDialog.svelte';
  import OfflineLoginDialog from './OfflineLoginDialog.svelte';
</script>

{#if accountsDialogOpen.value}
  {#if accountsDialogView.value === 'list'}<AccountListDialog />{:else}<OfflineLoginDialog />{/if}
{/if}
<LogoutConfirmDialog />
