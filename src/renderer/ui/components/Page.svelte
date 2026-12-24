<script lang="ts">
  import type { Snippet } from 'svelte';
  import { cx } from '../cx';
  import './Layout.css';

  interface PageProps {
    children: Snippet;
    label: string;
    scroll?: boolean;
    padded?: boolean;
    class?: string;
  }

  const { children, label, scroll = true, padded = true, class: className }: PageProps = $props();
</script>

<section class={cx('ui-page', 'enter', scroll && 'ui-page--scroll', padded && 'ui-page--padded', className)} aria-label={label}>
  {@render children()}
</section>
