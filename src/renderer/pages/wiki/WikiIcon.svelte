<script lang="ts">
  import { PixelIcon } from '../../ui';
  import { isWikiImage } from './wikiLinks';

  interface WikiIconProps {
    src: string;
    size: number;
  }

  const { src, size }: WikiIconProps = $props();
  let failed = $state(false);
</script>

{#if src && !failed && isWikiImage(src)}
  <img class="pixelated" {src} alt="" width={size} height={size} loading="lazy" draggable="false" onerror={() => (failed = true)} />
{:else}
  <PixelIcon name="spellbook" {size} />
{/if}
