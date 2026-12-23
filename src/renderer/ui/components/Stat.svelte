<script lang="ts">
  import type { Content as StatContent } from '../content';
  import { cx } from '../cx';
  import Content from './Content.svelte';
  import './Layout.css';

  interface StatProps {
    label: string;
    value: StatContent;
    hint?: StatContent | undefined;
    tone?: 'default' | 'success' | 'warning' | 'lumis';
  }

  const { label, value, hint, tone = 'default' }: StatProps = $props();
</script>

<div class="ui-stat">
  <div class="ui-stat__label">{label}</div>
  <div class="ui-stat__value num"><Content content={value} /></div>
  {#if hint}<div class={cx('ui-stat__hint', `ui-stat__hint--${tone}`)}><Content content={hint} /></div>{/if}
</div>
