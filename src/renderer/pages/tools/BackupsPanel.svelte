<script lang="ts">
  import { onMount } from 'svelte';
  import type { BackupEntry } from '../../../ipc/contract';
  import { api } from '../../state/api';
  import { log } from '../../state/console';
  import { Button, ConfirmDialog, EmptyState, IconButton, Panel, PixelIcon, Spinner, toast } from '../../ui';
  import { formatDayTime, formatSize } from '../../util/format';
  import { errorText } from './errorText';

  const KEPT_BACKUPS = 10;

  let backups = $state.raw<BackupEntry[] | null>(null);
  let creating = $state(false);
  let deleting = $state.raw<BackupEntry | null>(null);

  async function reload(): Promise<void> {
    try {
      backups = (await api.listBackups()).backups;
    } catch (error) {
      backups = [];
      toast(errorText(error), 'error');
    }
  }

  async function create(): Promise<void> {
    creating = true;
    try {
      await api.createBackup();
      toast('Sauvegarde créée.');
      log('Sauvegarde créée.', 'success');
      await reload();
    } catch (error) {
      toast(errorText(error), 'error');
    } finally {
      creating = false;
    }
  }

  async function confirmDelete(): Promise<void> {
    if (!deleting) return;
    try {
      backups = (await api.deleteBackup(deleting.name)).backups;
    } catch (error) {
      toast(errorText(error), 'error');
    }
  }

  onMount(() => void reload());
</script>

<Panel padding="lg" title="Sauvegardes" class="tools__panel">
  {#snippet actions()}
    <Button size="sm" variant="primary" loading={creating} onclick={() => void create()}>Sauvegarder maintenant</Button>
  {/snippet}
  <p class="tools__panel-meta">Mondes et configs, les {KEPT_BACKUPS} plus récentes sont gardées.</p>
  {#if backups === null}
    <div class="tools__loading">
      <Spinner label="Chargement des sauvegardes" />
    </div>
  {:else if backups.length === 0}
    <EmptyState pixel="chest" title="Aucune sauvegarde">Utilise Sauvegarder maintenant pour protéger tes mondes.</EmptyState>
  {:else}
    <ul class="tools__list">
      {#each backups as backup (backup.name)}
        <li class="tools__row">
          <PixelIcon name="chest" size={20} />
          <span class="tools__row-text">
            <span class="tools__row-title">{formatDayTime(backup.mtime)}</span>
            <span class="tools__row-sub">
              <span class="mono">{backup.name}</span>, <span class="num">{formatSize(backup.size)}</span>
            </span>
          </span>
          <span class="tools__row-actions">
            <IconButton glyph="trash" size="sm" tone="danger" label="Supprimer la sauvegarde" onclick={() => (deleting = backup)} />
          </span>
        </li>
      {/each}
    </ul>
  {/if}
  <ConfirmDialog
    open={deleting !== null}
    title="Supprimer la sauvegarde"
    description={deleting ? `${deleting.name} sera supprimée définitivement.` : ''}
    confirmLabel="Supprimer"
    danger
    onconfirm={confirmDelete}
    onclose={() => (deleting = null)}
  />
</Panel>
