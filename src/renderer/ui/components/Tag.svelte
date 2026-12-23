<script lang="ts">
  import type { Snippet } from 'svelte';
  import { cx } from '../cx';
  import type { Tone } from '../tone';
  import StatusDot from './StatusDot.svelte';
  import './Tag.css';

  interface TagProps {
    children: Snippet;
    tone?: Tone;
    dot?: boolean;
    class?: string;
  }

  const { children, tone = 'neutral', dot = false, class: className }: TagProps = $props();
</script>

<span class={cx('ui-tag', `ui-tag--${tone}`, className)}>
  {#if dot}<StatusDot {tone} />{/if}
  {@render children()}
</span>
