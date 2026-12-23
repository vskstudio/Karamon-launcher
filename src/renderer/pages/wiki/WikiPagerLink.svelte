<script lang="ts">
  import type { WikiEntry } from '../../state/wiki';
  import { cx, Glyph, PanelButton } from '../../ui';
  import { openWikiPage } from './wikiLinks';

  interface WikiPagerLinkProps {
    entry: WikiEntry;
    direction: 'previous' | 'next';
  }

  const { entry, direction }: WikiPagerLinkProps = $props();
</script>

<PanelButton onclick={() => openWikiPage(entry.slug)} class={cx('wiki-pager__link', direction === 'next' && 'wiki-pager__link--next')}>
  <span class="wiki-pager__direction">
    {#if direction === 'previous'}
      <Glyph name="chevronLeft" size={14} />
      Page précédente
    {:else}
      Page suivante
      <Glyph name="chevronRight" size={14} />
    {/if}
  </span>
  <span class="wiki-pager__name">{entry.title}</span>
</PanelButton>
