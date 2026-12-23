<script lang="ts">
  import { onMount } from 'svelte';
  import { refreshStats, resetStats, stats } from '../../state/stats';
  import { Button, ConfirmDialog, Panel, Stat, toast } from '../../ui';
  import { formatDuration, formatNumber, formatShortDate } from '../../util/format';

  let confirming = $state(false);
  const played = $derived(stats.value);

  onMount(() => void refreshStats().catch(() => undefined));

  async function reset(): Promise<void> {
    try {
      await resetStats();
      toast('Activité réinitialisée.');
    } catch (error) {
      toast(error instanceof Error ? error.message : String(error), 'error');
    }
  }
</script>

<Panel padding="lg" title="Ton activité">
  {#snippet actions()}
    <Button size="sm" variant="ghost" onclick={() => (confirming = true)}>Réinitialiser</Button>
  {/snippet}
  <div class="settings__stats">
    <Stat label="Temps de jeu" value={played ? formatDuration(played.totalPlayMs) : '…'} />
    <Stat label="Sessions" value={played ? formatNumber(played.sessions) : '…'} />
    <Stat label="Première fois" value={played ? (played.firstPlayedAt ? formatShortDate(played.firstPlayedAt) : 'Jamais') : '…'} />
  </div>
  <ConfirmDialog
    open={confirming}
    title="Réinitialiser ton activité ?"
    description="Le temps de jeu et le nombre de sessions repartent de zéro."
    confirmLabel="Réinitialiser"
    danger
    onconfirm={reset}
    onclose={() => (confirming = false)}
  />
</Panel>
