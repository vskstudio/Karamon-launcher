<script lang="ts">
  import type { MinecraftProfile } from '../../../ipc/contract';
  import { closeAccountsDialog, requestLogout, selectAccount } from '../../state/accounts';
  import { navigate } from '../../state/navigation';
  import { Button, Tag } from '../../ui';

  interface AccountListActionsProps {
    profile: MinecraftProfile;
    active: boolean;
  }

  const { profile, active }: AccountListActionsProps = $props();

  function openSkin(): void {
    closeAccountsDialog();
    navigate('skins', profile.id);
  }

  function logout(): void {
    closeAccountsDialog();
    requestLogout(profile);
  }

  function use(): void {
    closeAccountsDialog();
    void selectAccount(profile);
  }
</script>

{#if profile.kind === 'offline'}
  <Button size="sm" variant="ghost" pixel="players" onclick={openSkin}>Skin</Button>
{/if}
{#if active}
  <Tag tone="success">Actif</Tag>
  <Button size="sm" variant="ghost" onclick={logout}>Se déconnecter</Button>
{:else}
  <Button size="sm" onclick={use}>Utiliser</Button>
{/if}
