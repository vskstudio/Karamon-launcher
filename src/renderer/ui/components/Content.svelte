<script lang="ts">
  import type { Content } from '../content';

  interface ContentProps {
    content: Content;
  }

  const { content }: ContentProps = $props();
</script>

{#if typeof content === 'string'}{content}{:else}{@render content()}{/if}
