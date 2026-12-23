<script lang="ts">
  import { api } from '../../state/api';
  import { wikiIndex, type WikiEntry } from '../../state/wiki';
  import { Button, Glyph } from '../../ui';
  import SeasonCallout from './SeasonCallout.svelte';
  import WikiIcon from './WikiIcon.svelte';
  import { openWikiPage, WIKI_SITE } from './wikiLinks';

  interface WikiHomeProps {
    entries: readonly WikiEntry[];
  }

  const FEATURED = ['bien-debuter', 'commandes', 'boutique'] as const;

  const { entries }: WikiHomeProps = $props();
  const groups = $derived(wikiIndex.value.status === 'ready' ? wikiIndex.value.data : []);
  const featured = $derived(
    FEATURED.map((slug) => entries.find((entry) => entry.slug === slug)).filter((entry): entry is WikiEntry => entry !== undefined),
  );
</script>

<div class="wiki-home">
  <header class="wiki-home__hero">
    <div class="wiki-home__hero-text">
      <p class="ui-eyebrow">Wiki Karamon</p>
      <h1 class="wiki-home__title">Tout pour bien jouer</h1>
      <p class="wiki-home__lede">
        Les mondes, la progression, les Pokémon rares, l’économie et les guildes. Lisible même pendant une partie, et hors ligne avec la
        dernière copie.
      </p>
    </div>
    <Button size="sm" glyph="external" onclick={() => void api.openExternal(WIKI_SITE)}>Ouvrir sur le site</Button>
  </header>

  <div class="wiki-home__top">
    {#if featured.length > 0}
      <section class="wiki-home__featured" aria-label="Pour commencer">
        {#each featured as entry (entry.slug)}
          <button type="button" class="wiki-home__feature surface" onclick={() => openWikiPage(entry.slug)}>
            <WikiIcon src={entry.icon} size={36} />
            <span class="wiki-home__feature-text">
              <span class="wiki-home__feature-group">{entry.group}</span>
              <strong>{entry.title}</strong>
            </span>
          </button>
        {/each}
      </section>
    {/if}
    <SeasonCallout />
  </div>

  <div class="wiki-home__groups">
    {#each groups as group (group.name)}
      <section class="wiki-home__group" aria-label={group.name}>
        <h2 class="ui-eyebrow">{group.name}</h2>
        <div class="wiki-home__cards">
          {#each group.pages as page (page.slug)}
            <button type="button" class="wiki-home__card" onclick={() => openWikiPage(page.slug)}>
              <WikiIcon src={page.icon} size={24} />
              <span>{page.title}</span>
              <Glyph name="chevronRight" size={14} class="wiki-home__card-arrow" />
            </button>
          {/each}
        </div>
      </section>
    {/each}
  </div>
</div>
