<script lang="ts">
  import type { Snippet } from 'svelte';
  import { cx } from '../cx';
  import './Panel.css';

  interface PanelButtonProps {
    children?: Snippet;
    onclick: () => void;
    label?: string;
    describedBy?: string;
    class?: string;
  }

  const { children, onclick, label, describedBy, class: className }: PanelButtonProps = $props();
</script>

<button
  type="button"
  class={cx('ui-panel', 'ui-panel--button', 'surface', 'ui-panel--pad-md', className)}
  aria-label={label}
  aria-describedby={describedBy}
  {onclick}
>
  {@render children?.()}
</button>
