<script lang="ts">
  import { activeTask, isBusy, repairInstall } from '../../state/tasks';
  import { Button, Panel, SettingRow } from '../../ui';

  const repairing = $derived(activeTask.value === 'repair');
</script>

<Panel padding="lg" title="Maintenance">
  <SettingRow
    title="Réparer l’installation"
    description="Revérifie chaque fichier du pack, retélécharge ceux qui sont abîmés et répare les configs vides. Utile si le jeu plante au démarrage."
  >
    {#snippet control({ descriptionId })}
      <Button loading={repairing} disabled={isBusy.value && !repairing} describedBy={descriptionId} onclick={() => void repairInstall()}>
        Réparer
      </Button>
    {/snippet}
  </SettingRow>
</Panel>
