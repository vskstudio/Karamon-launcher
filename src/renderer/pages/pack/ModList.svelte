<script lang="ts">
  import type { ModsListResult } from '../../../ipc/contract';
  import { activeTask, isBusy, syncPack } from '../../state/tasks';
  import { Button, EmptyState, Tag } from '../../ui';
  import { formatSize } from '../../util/format';
  import { modDisplayName, modInitial } from './modNames';

  interface ModListProps {
    mods: ModsListResult['mods'];
    query: string;
  }

  const { mods, query }: ModListProps = $props();
  const sorted = $derived([...mods].sort((a, b) => a.name.localeCompare(b.name, 'fr')));
  const visible = $derived.by(() => {
    const needle = query.trim().toLowerCase();
    if (!needle) return sorted;
    return sorted.filter((mod) => mod.name.toLowerCase().includes(needle) || modDisplayName(mod.name).toLowerCase().includes(needle));
  });
</script>

{#if sorted.length === 0}
  <EmptyState pixel="chest" title="Aucun mod installé">
    Synchronise le pack pour télécharger les mods du serveur.
    {#snippet actions()}
      <Button variant="primary" loading={activeTask.value === 'sync'} disabled={isBusy.value} onclick={() => void syncPack()}>
        Synchroniser
      </Button>
    {/snippet}
  </EmptyState>
{:else if visible.length === 0}
  <EmptyState pixel="magnifier" title="Aucun résultat">Aucun mod ne contient « {query.trim()} ».</EmptyState>
{:else}
  <ul class="pack__list">
    {#each visible as mod (mod.name)}
      <li class="pack__mod">
        <span class="pack__initial" aria-hidden="true">{modInitial(mod.name)}</span>
        <span class="pack__mod-text">
          <span class="pack__mod-name">{modDisplayName(mod.name)}</span>
          <span class="pack__mod-file mono">{mod.name}</span>
        </span>
        {#if mod.disabled}<Tag tone="warning">Désactivé par tes réglages</Tag>{/if}
        <span class="pack__mod-size num">{formatSize(mod.size)}</span>
      </li>
    {/each}
  </ul>
{/if}
