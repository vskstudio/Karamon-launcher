<script lang="ts">
  import { log } from '../../state/console';
  import { dirtySettingKeys, discardSettings, saveSettings } from '../../state/settings';
  import { Button, StatusDot, toast } from '../../ui';
  import { formatNumber } from '../../util/format';

  let saving = $state(false);
  const count = $derived(dirtySettingKeys.value.length);

  async function save(): Promise<void> {
    saving = true;
    try {
      await saveSettings();
      toast('Réglages enregistrés.');
      log('Réglages enregistrés.', 'success');
    } catch (error) {
      toast(`Enregistrement impossible : ${error instanceof Error ? error.message : String(error)}`, 'error');
    } finally {
      saving = false;
    }
  }
</script>

{#if count > 0}
  <div class="settings__savebar surface surface--accent" role="region" aria-label="Modifications non enregistrées">
    <StatusDot tone="warning" />
    <span class="settings__savebar-text" role="status">
      {count === 1 ? '1 modification non enregistrée' : `${formatNumber(count)} modifications non enregistrées`}
    </span>
    <Button variant="ghost" disabled={saving} onclick={discardSettings}>Annuler</Button>
    <Button variant="primary" loading={saving} onclick={() => void save()}>Enregistrer</Button>
  </div>
{/if}
