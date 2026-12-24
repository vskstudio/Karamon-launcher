<script lang="ts">
  import { KARAMON } from '../../../shared/Karamon';
  import { loadWikiIndex, wikiEntries, wikiIndex } from '../../state/wiki';
  import { Button, EmptyState, Spinner } from '../../ui';
  import WikiHome from './WikiHome.svelte';

  const entries = $derived(wikiEntries.value);
  const index = $derived(wikiIndex.value);
</script>

{#if index.status === 'ready' && entries.length > 0}
  <WikiHome {entries} />
{:else}
  <div class="wiki-state">
    {#if index.status === 'error'}
      <EmptyState pixel="spellbook" title="Wiki indisponible">
        Le launcher n’a pas pu joindre {KARAMON.websiteHost} et le wiki n’est pas encore en cache. Vérifie ta connexion puis réessaie.
        {#snippet actions()}
          <Button variant="primary" glyph="refresh" onclick={() => void loadWikiIndex(true)}>Réessayer</Button>
        {/snippet}
      </EmptyState>
    {:else if index.status === 'ready'}
      <EmptyState pixel="spellbook" title="Le wiki est vide">Aucune page n’est publiée pour l’instant.</EmptyState>
    {:else}
      <Spinner size={28} label="Chargement du wiki" />
    {/if}
  </div>
{/if}
