<script lang="ts">
  import type { Snippet } from 'svelte';
  import { cx } from '../cx';
  import './Tag.css';

  interface BadgeProps {
    children: Snippet;
    tone?: 'accent' | 'gold' | 'lumis';
    label?: string;
    class?: string;
  }

  const { children, tone = 'accent', label, class: className }: BadgeProps = $props();
</script>

<span class={cx('ui-badge', `ui-badge--${tone}`, className)} aria-label={label}>{@render children()}</span>
