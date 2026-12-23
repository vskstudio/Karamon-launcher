<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '../../state/api';
  import { loadPackInfo, packInfo } from '../../state/content';
  import { activeTask, isBusy, onTaskCompleted, repairInstall, syncPack } from '../../state/tasks';
  import { Button, EmptyState, Page, PageHeader, Panel, Spinner, TextField, toast } from '../../ui';
  import { formatNumber } from '../../util/format';
  import ModList from './ModList.svelte';
  import type { ModsState } from './modsState';
  import PackStats from './PackStats.svelte';
  import './pack.css';

  const repairNoteId = $props.id();
  let mods = $state.raw<ModsState>({ status: 'loading' });
  let query = $state('');
  const task = $derived(activeTask.value);
  const busy = $derived(isBusy.value);
  const info = $derived(packInfo.value);
  const title = $derived(mods.status === 'ready' ? `Mods (${formatNumber(mods.data.mods.length)})` : 'Mods');

  async function loadMods(): Promise<void> {
    try {
      mods = { status: 'ready', data: await api.listMods() };
    } catch {
      mods = { status: 'error' };
    }
  }

  async function openFolder(): Promise<void> {
    try {
      await api.openInstance();
    } catch {
      toast('Impossible d’ouvrir le dossier.', 'error');
    }
  }

  onMount(() => {
    void loadPackInfo();
    void loadMods();
    return onTaskCompleted((kind) => {
      if (kind === 'sync' || kind === 'repair' || kind === 'play') void loadMods();
      if (kind === 'sync' || kind === 'repair') void loadPackInfo();
    });
  });
</script>

<Page label="Modpack" class="pack">
  <PageHeader
    eyebrow="Installation"
    title="Modpack"
    description={info?.baseName
      ? `Basé sur ${info.baseName}, avec les mods Karamon et les configs du serveur.`
      : 'Les mods du serveur, synchronisés avec Karamon.'}
  >
    {#snippet actions()}
      <Button glyph="folder" onclick={() => void openFolder()}>Ouvrir le dossier</Button>
      <Button
        loading={task === 'repair'}
        disabled={busy && task !== 'repair'}
        describedBy={repairNoteId}
        onclick={() => void repairInstall()}
      >
        Réparer
      </Button>
      <Button
        variant="primary"
        glyph="refresh"
        loading={task === 'sync'}
        disabled={busy && task !== 'sync'}
        onclick={() => void syncPack()}
      >
        Synchroniser
      </Button>
    {/snippet}
  </PageHeader>
  <PackStats {mods} />
  <Panel padding="lg" {title}>
    {#snippet actions()}
      <TextField
        type="search"
        label="Chercher un mod"
        hideLabel
        placeholder="Chercher un mod"
        value={query}
        oninput={(value) => (query = value)}
        class="pack__search"
      />
    {/snippet}
    {#if mods.status === 'loading'}
      <div class="pack__loading"><Spinner label="Chargement des mods" /></div>
    {:else if mods.status === 'error'}
      <EmptyState pixel="chest" title="Liste indisponible">Impossible de lire le dossier des mods.</EmptyState>
    {:else}
      <ModList mods={mods.data.mods} {query} />
    {/if}
    <footer class="pack__foot">
      <p id={repairNoteId} class="pack__note">
        Réparer retélécharge les fichiers du pack manquants ou abîmés. Tes mondes ne sont pas touchés.
      </p>
      {#if mods.status === 'ready'}<p class="pack__dir mono" title={mods.data.dir}>{mods.data.dir}</p>{/if}
    </footer>
  </Panel>
</Page>
