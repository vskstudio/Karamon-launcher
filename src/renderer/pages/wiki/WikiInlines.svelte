<script lang="ts">
  import type { WikiInline } from '../../../ipc/contract';
  import { cx, Glyph } from '../../ui';
  import { followWikiLink, isWikiImage } from './wikiLinks';

  type WikiLink = Extract<WikiInline, { kind: 'link' }>;

  interface WikiInlinesProps {
    items: readonly WikiInline[];
  }

  const { items }: WikiInlinesProps = $props();

  function follow(event: MouseEvent, link: WikiLink): void {
    event.preventDefault();
    followWikiLink(link.href, link.wikiSlug);
  }
</script>

{#snippet inlines(inner: readonly WikiInline[])}
  {#each inner as item, index (index)}
    {#if item.kind === 'text'}
      {item.text}
    {:else if item.kind === 'strong'}
      <strong>{@render inlines(item.children)}</strong>
    {:else if item.kind === 'em'}
      <em>{@render inlines(item.children)}</em>
    {:else if item.kind === 'code'}
      <code class="wiki-code">{item.text}</code>
    {:else if item.kind === 'link'}
      {@render link(item)}
    {:else if isWikiImage(item.src)}
      <img class="wiki-inline-image pixelated" src={item.src} alt={item.alt} loading="lazy" decoding="async" />
    {/if}
  {/each}
{/snippet}

{#snippet link(item: WikiLink)}
  {const external = $derived(item.wikiSlug === null)}
  <a
    class={cx('wiki-link', external && 'wiki-link--external')}
    href={item.href}
    onclick={(event) => follow(event, item)}
    onauxclick={(event) => event.preventDefault()}
    >{@render inlines(item.children)}{#if external}<Glyph name="external" size={11} class="wiki-link__external" />{/if}</a
  >
{/snippet}

{@render inlines(items)}
