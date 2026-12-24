<script lang="ts">
  import { api } from '../../state/api';
  import { refreshHorizon } from '../../state/horizon';
  import { activeTask, isBusy, repairHorizon } from '../../state/tasks';
  import { Button, ConfirmDialog, SettingRow, toast } from '../../ui';

  let confirming = $state(false);
  const repairing = $derived(activeTask.value === 'repair');

  async function repair(): Promise<void> {
    await repairHorizon();
    await refreshHorizon();
  }

  async function uninstall(): Promise<void> {
    try {
      await api.uninstallHorizon();
      toast('Horizon est désinstallé.');
    } catch (error) {
      toast(error instanceof Error ? error.message : String(error), 'error');
    }
    await refreshHorizon();
  }
</script>

<SettingRow
  title="Installation d’Horizon"
  description="Réparer réinstalle Horizon et garde tes réglages. Désinstaller supprime tout son dossier, le client Java reste en place."
>
  {#snippet control({ descriptionId })}
    <Button loading={repairing} disabled={isBusy.value && !repairing} describedBy={descriptionId} onclick={() => void repair()}>
      Réparer
    </Button>
    <Button variant="ghost" disabled={isBusy.value} describedBy={descriptionId} onclick={() => (confirming = true)}>Désinstaller</Button>
    <ConfirmDialog
      open={confirming}
      title="Désinstaller Horizon ?"
      description="Le dossier d’Horizon et ses réglages sont supprimés. Le client Java n’est pas touché."
      confirmLabel="Désinstaller"
      danger
      onconfirm={uninstall}
      onclose={() => (confirming = false)}
    />
  {/snippet}
</SettingRow>
