<script lang="ts">
  import type { WikiBlock, WikiCalloutTone } from '../../../ipc/contract';
  import WikiInlines from './WikiInlines.svelte';
  import { headingDomId, isWikiImage } from './wikiLinks';
  import WikiTable from './WikiTable.svelte';

  interface WikiBlocksProps {
    blocks: readonly WikiBlock[];
  }

  const calloutTitles: Readonly<Record<WikiCalloutTone, string>> = {
    note: 'À savoir',
    tip: 'Astuce',
    warning: 'Attention',
    important: 'Important',
  };

  const { blocks }: WikiBlocksProps = $props();
</script>

{#snippet stack(inner: readonly WikiBlock[])}
  {#each inner as block, index (index)}
    {#if block.kind === 'heading'}
      <svelte:element this={`h${block.level}`} id={headingDomId(block.id)} class="wiki-heading wiki-heading--{block.level}">
        {block.text}
      </svelte:element>
    {:else if block.kind === 'paragraph'}
      <p class="wiki-paragraph"><WikiInlines items={block.content} /></p>
    {:else if block.kind === 'list'}
      <svelte:element this={block.ordered ? 'ol' : 'ul'} class="wiki-list">
        {#each block.items as item, itemIndex (itemIndex)}
          <li><WikiInlines items={item} /></li>
        {/each}
      </svelte:element>
    {:else if block.kind === 'callout'}
      {const title = $derived(block.title || calloutTitles[block.tone])}
      <aside class="wiki-callout wiki-callout--{block.tone}" aria-label={title}>
        <p class="wiki-callout__title">{title}</p>
        {@render stack(block.blocks)}
      </aside>
    {:else if block.kind === 'table'}
      <WikiTable {block} />
    {:else if isWikiImage(block.src)}
      <figure class="wiki-figure">
        <img src={block.src} alt={block.alt} loading="lazy" decoding="async" />
      </figure>
    {/if}
  {/each}
{/snippet}

{@render stack(blocks)}
