<script lang="ts">
  import { KARAMON } from '../../../shared/Karamon';
  import { navigate } from '../../state/navigation';
  import { loadWikiPage, wikiEntries, wikiPages } from '../../state/wiki';
  import { Button, EmptyState, Spinner } from '../../ui';
  import WikiArticle from './WikiArticle.svelte';

  interface WikiPageViewProps {
    slug: string;
  }

  const { slug }: WikiPageViewProps = $props();
  const entries = $derived(wikiEntries.value);
  const loaded = $derived(wikiPages.value[slug]);
  const position = $derived(entries.findIndex((entry) => entry.slug === slug));
</script>

{#if loaded?.status === 'ready'}
  <WikiArticle
    page={loaded.page}
    group={loaded.page.group || entries[position]?.group || ''}
    previous={position > 0 ? (entries[position - 1] ?? null) : null}
    next={position === -1 ? null : (entries[position + 1] ?? null)}
  />
{:else}
  <div class="wiki-state">
    {#if loaded?.status === 'error'}
      <EmptyState pixel="globe" title="Page indisponible hors ligne">
        Cette page n’est pas encore en cache et {KARAMON.websiteHost} ne répond pas. Vérifie ta connexion puis réessaie.
        {#snippet actions()}
          <Button variant="primary" glyph="refresh" onclick={() => void loadWikiPage(slug, true)}>Réessayer</Button>
        {/snippet}
      </EmptyState>
    {:else if loaded?.status === 'missing'}
      <EmptyState pixel="magnifier" title="Page introuvable">
        Cette page n’existe pas ou a été déplacée sur le wiki.
        {#snippet actions()}
          <Button glyph="chevronLeft" onclick={() => navigate('wiki')}>Retour au wiki</Button>
        {/snippet}
      </EmptyState>
    {:else}
      <Spinner size={28} label="Chargement de la page" />
    {/if}
  </div>
{/if}
