<script lang="ts">
  import { onMount } from 'svelte';
  import type { ScreenshotEntry } from '../../../ipc/contract';
  import { api } from '../../state/api';
  import { ConfirmDialog, EmptyState, Page, PageHeader, Segmented, Spinner, TextField, toast, type SegmentedItem } from '../../ui';
  import { formatNumber, formatSize, formatTime } from '../../util/format';
  import { groupByDay } from './dayGroups';
  import ScreenshotViewer from './ScreenshotViewer.svelte';
  import './captures.css';

  type SortOrder = 'recent' | 'oldest';

  const sortItems: readonly SegmentedItem<SortOrder>[] = [
    { value: 'recent', label: 'Plus récentes' },
    { value: 'oldest', label: 'Plus anciennes' },
  ];

  let shots = $state.raw<ScreenshotEntry[] | null>(null);
  let query = $state('');
  let sort = $state<SortOrder>('recent');
  let viewing = $state<string | null>(null);
  let deleting = $state.raw<ScreenshotEntry | null>(null);

  const visible = $derived.by(() => {
    const needle = query.trim().toLowerCase();
    const direction = sort === 'recent' ? -1 : 1;
    return (shots ?? []).filter((item) => item.name.toLowerCase().includes(needle)).sort((a, b) => (a.mtime - b.mtime) * direction);
  });
  const viewingIndex = $derived(visible.findIndex((item) => item.name === viewing));
  const count = $derived(shots?.length ?? 0);
  const totalSize = $derived((shots ?? []).reduce((sum, item) => sum + item.size, 0));
  const description = $derived.by(() => {
    if (shots === null) return 'Tes captures F2, rangées par jour.';
    if (count === 0) return 'Appuie sur F2 en jeu pour prendre une capture.';
    return `${formatNumber(count)} capture${count > 1 ? 's' : ''}, ${formatSize(totalSize)}. Clique pour agrandir, F2 en jeu pour en prendre une.`;
  });

  onMount(async () => {
    try {
      shots = (await api.listScreenshots()).screenshots;
    } catch {
      shots = [];
      toast('Impossible de charger les captures.', 'error');
    }
  });

  async function copyScreenshot(entry: ScreenshotEntry): Promise<void> {
    try {
      await api.copyScreenshot(entry.name);
      toast('Capture copiée.');
    } catch {
      toast('Copie impossible.', 'error');
    }
  }

  async function removeScreenshot(): Promise<void> {
    if (!deleting) return;
    const { name } = deleting;
    const shown = visible;
    const position = shown.findIndex((item) => item.name === name);
    let next: ScreenshotEntry[];
    try {
      next = (await api.deleteScreenshot(name)).screenshots;
    } catch {
      toast('Suppression impossible.', 'error');
      return;
    }
    shots = next;
    toast('Capture supprimée.');
    if (viewing !== name) return;
    const remaining = shown.filter((item) => item.name !== name && next.some((shot) => shot.name === item.name));
    viewing = remaining[Math.min(position, remaining.length - 1)]?.name ?? null;
  }
</script>

<Page label="Captures" class="captures">
  <PageHeader eyebrow="Souvenirs" title="Captures d’écran" {description} />
  {#if shots === null}
    <div class="captures__loading"><Spinner label="Chargement des captures" /></div>
  {:else if count === 0}
    <EmptyState pixel="compass" title="Aucune capture">Appuie sur F2 en jeu pour en prendre une.</EmptyState>
  {:else}
    <div class="captures__toolbar">
      <TextField
        type="search"
        label="Rechercher une capture"
        hideLabel
        placeholder="Rechercher une capture"
        value={query}
        oninput={(value) => (query = value)}
        class="captures__search"
      />
      <Segmented items={sortItems} value={sort} onchange={(value) => (sort = value)} label="Ordre des captures" size="sm" />
    </div>
    {#each groupByDay(visible) as group (group.key)}
      <section class="captures__group" aria-label={group.label}>
        <h2 class="captures__day">
          <span class="ui-eyebrow">{group.label}</span>
          <span class="captures__count num">{formatNumber(group.items.length)}</span>
        </h2>
        <div class="captures__grid">
          {#each group.items as item (item.name)}
            <button
              type="button"
              class="captures__tile surface"
              aria-label="Capture de {formatTime(item.mtime)}"
              title={item.name}
              onclick={() => (viewing = item.name)}
            >
              <img src={item.thumbnailUrl} alt="" loading="lazy" decoding="async" draggable="false" />
              <span class="captures__time num" aria-hidden="true">{formatTime(item.mtime)}</span>
            </button>
          {/each}
        </div>
      </section>
    {:else}
      <EmptyState pixel="magnifier" title="Aucun résultat">Aucune capture ne correspond à ta recherche.</EmptyState>
    {/each}
  {/if}
  <ScreenshotViewer
    entries={visible}
    index={viewingIndex >= 0 ? viewingIndex : null}
    onindexchange={(index) => (viewing = visible[index]?.name ?? null)}
    onclose={() => (viewing = null)}
    oncopy={(entry) => void copyScreenshot(entry)}
    ondelete={(entry) => (deleting = entry)}
  />
  <ConfirmDialog
    open={deleting !== null}
    title="Supprimer la capture"
    description={deleting ? `${deleting.name} sera supprimée définitivement.` : ''}
    confirmLabel="Supprimer"
    danger
    onconfirm={removeScreenshot}
    onclose={() => (deleting = null)}
  />
</Page>
