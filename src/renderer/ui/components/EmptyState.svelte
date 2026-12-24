<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { PixelIconName } from '../pixelIcons';
  import PixelIcon from './PixelIcon.svelte';
  import './Layout.css';

  interface EmptyStateProps {
    pixel: PixelIconName;
    title: string;
    children?: Snippet;
    actions?: Snippet;
  }

  const { pixel, title, children, actions }: EmptyStateProps = $props();
</script>

<div class="ui-empty">
  <PixelIcon name={pixel} size={40} />
  <div class="ui-empty__title">{title}</div>
  {#if children}<div class="ui-empty__text">{@render children()}</div>{/if}
  {#if actions}<div class="ui-empty__actions">{@render actions()}</div>{/if}
</div>
