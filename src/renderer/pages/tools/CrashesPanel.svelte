<script lang="ts">
  import { onMount } from 'svelte';
  import type { CrashReport } from '../../../ipc/contract';
  import { crashReports, deleteCrash, latestCrashIsOutOfMemory, recentCrashCount, refreshCrashes } from '../../state/crashes';
  import { navigate } from '../../state/navigation';
  import { Banner, Button, ConfirmDialog, EmptyState, Panel, Spinner, Tag, toast } from '../../ui';
  import { formatNumber } from '../../util/format';
  import CrashRow from './CrashRow.svelte';
  import CrashViewer from './CrashViewer.svelte';
  import { errorText } from './errorText';

  let viewing = $state.raw<CrashReport | null>(null);
  let deleting = $state.raw<CrashReport | null>(null);
  let failure = $state<string | null>(null);
  const reports = $derived(crashReports.value);
  const recent = $derived(recentCrashCount.value);

  async function load(): Promise<void> {
    failure = null;
    try {
      await refreshCrashes();
    } catch (error) {
      failure = errorText(error);
    }
  }

  async function confirmDelete(): Promise<void> {
    if (!deleting) return;
    try {
      await deleteCrash(deleting.name);
    } catch (error) {
      toast(errorText(error), 'error');
    }
  }

  onMount(() => void load());
</script>

{#snippet recentCrashes()}
  <Tag tone="warning">{recent === 1 ? '1 récent' : `${formatNumber(recent)} récents`}</Tag>
{/snippet}

<Panel padding="lg" title="Rapports de crash" class="tools__panel" actions={recent > 0 ? recentCrashes : undefined}>
  {#if latestCrashIsOutOfMemory.value}
    <Banner pixel="lightning" tone="warning">
      Le dernier crash vient d’un manque de mémoire. Augmente la RAM allouée.
      {#snippet actions()}
        <Button size="sm" variant="primary" onclick={() => navigate('settings', 'memory')}>Ouvrir les réglages</Button>
      {/snippet}
    </Banner>
  {/if}
  {#if failure}
    <EmptyState pixel="magnifier" title="Rapports illisibles">
      {failure}
      {#snippet actions()}
        <Button glyph="refresh" onclick={() => void load()}>Réessayer</Button>
      {/snippet}
    </EmptyState>
  {:else if reports === null}
    <div class="tools__loading">
      <Spinner label="Chargement des rapports" />
    </div>
  {:else if reports.length === 0}
    <EmptyState pixel="shield" title="Aucun crash détecté">Les rapports du jeu apparaîtront ici en cas de problème.</EmptyState>
  {:else}
    <ul class="tools__list">
      {#each reports as report (report.name)}
        <CrashRow {report} onopen={() => (viewing = report)} ondelete={() => (deleting = report)} />
      {/each}
    </ul>
  {/if}
  <CrashViewer report={viewing} onclose={() => (viewing = null)} />
  <ConfirmDialog
    open={deleting !== null}
    title="Supprimer le rapport"
    description={deleting ? `${deleting.name} sera supprimé définitivement.` : ''}
    confirmLabel="Supprimer"
    danger
    onconfirm={confirmDelete}
    onclose={() => (deleting = null)}
  />
</Panel>
