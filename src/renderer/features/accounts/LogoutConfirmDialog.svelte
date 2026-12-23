<script lang="ts">
  import { confirmLogout, logoutRequest } from '../../state/accounts';
  import { Button, Dialog } from '../../ui';

  const profile = $derived(logoutRequest.value);

  function cancel(): void {
    logoutRequest.value = null;
  }
</script>

<Dialog
  open={profile !== null}
  onclose={cancel}
  role="alertdialog"
  size="sm"
  title={profile ? `Se déconnecter de ${profile.name} ?` : ''}
  description={profile?.kind === 'offline'
    ? 'Le launcher oublie ce pseudo. Ton compte Karamon et ton mot de passe restent sur le serveur : tu pourras revenir avec le même pseudo.'
    : 'Il faudra te reconnecter avec Microsoft pour jouer avec ce compte.'}
>
  {#snippet footer()}
    <Button variant="ghost" onclick={cancel}>Annuler</Button>
    <Button variant="danger" onclick={() => void confirmLogout()}>Se déconnecter</Button>
  {/snippet}
</Dialog>
