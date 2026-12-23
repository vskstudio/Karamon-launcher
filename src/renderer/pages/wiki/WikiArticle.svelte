<script lang="ts">
  import type { WikiPage } from '../../../ipc/contract';
  import { api } from '../../state/api';
  import type { WikiEntry } from '../../state/wiki';
  import { Button, cx } from '../../ui';
  import WikiBlocks from './WikiBlocks.svelte';
  import { openWikiPage, WIKI_SITE } from './wikiLinks';
  import WikiPagerLink from './WikiPagerLink.svelte';

  interface WikiArticleProps {
    page: WikiPage;
    group: string;
    previous: WikiEntry | null;
    next: WikiEntry | null;
  }

  const MIN_TOC_HEADINGS = 3;

  const { page, group, previous, next }: WikiArticleProps = $props();
  const headings = $derived(
    page.blocks.flatMap((block) => (block.kind === 'heading' && block.level === 2 ? [{ id: block.id, text: block.text }] : [])),
  );
  const showToc = $derived(headings.length >= MIN_TOC_HEADINGS);
</script>

<article class="wiki-article" aria-label={page.title}>
  {#key page.slug}
    <header class="wiki-cover">
      <div class="wiki-cover__text">
        <div class="wiki-cover__titles">
          <p class="ui-eyebrow wiki-cover__crumbs">{group ? `Wiki · ${group}` : 'Wiki'}</p>
          <h1 class="wiki-cover__title selectable">{page.title}</h1>
        </div>
        <Button size="sm" glyph="external" onclick={() => void api.openExternal(`${WIKI_SITE}${page.slug}`)}>Ouvrir sur le site</Button>
      </div>
    </header>
  {/key}
  <div class={cx('wiki-body', showToc && 'wiki-body--toc')}>
    {#if showToc}
      <nav class="wiki-toc" aria-label="Sur cette page">
        <p class="ui-eyebrow wiki-toc__title">Sur cette page</p>
        <ul class="wiki-toc__list">
          {#each headings as heading (heading.id)}
            <li>
              <button type="button" class="wiki-toc__item" onclick={() => openWikiPage(page.slug, heading.id)}>{heading.text}</button>
            </li>
          {/each}
        </ul>
      </nav>
    {/if}
    <div class="wiki-main">
      <div class="wiki-content selectable">
        {#if page.lede}<p class="wiki-lede">{page.lede}</p>{/if}
        <WikiBlocks blocks={page.blocks} />
      </div>
      {#if previous || next}
        <nav class="wiki-pager" aria-label="Pages voisines">
          {#if previous}<WikiPagerLink entry={previous} direction="previous" />{:else}<span></span>{/if}
          {#if next}<WikiPagerLink entry={next} direction="next" />{:else}<span></span>{/if}
        </nav>
      {/if}
    </div>
  </div>
</article>
