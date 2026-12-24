<script lang="ts">
  import type { Snippet } from 'svelte';
  import { cx } from '../cx';
  import './Panel.css';

  interface PanelProps {
    children?: Snippet;
    padding?: 'md' | 'lg';
    title?: string;
    actions?: Snippet | undefined;
    class?: string;
  }

  const { children, padding = 'md', title, actions, class: className }: PanelProps = $props();
  const titleId = $props.id();
</script>

<section class={cx('ui-panel', 'surface', `ui-panel--pad-${padding}`, className)} aria-labelledby={title ? titleId : undefined}>
  {#if title || actions}
    <header class="ui-panel__head">
      {#if title}<h2 id={titleId} class="ui-panel__title">{title}</h2>{:else}<span></span>{/if}
      {#if actions}<div class="ui-panel__actions">{@render actions()}</div>{/if}
    </header>
  {/if}
  {@render children?.()}
</section>
