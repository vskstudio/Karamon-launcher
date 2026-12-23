<script lang="ts">
  import type { Snippet } from 'svelte';
  import { cx } from '../cx';
  import type { PixelIconName } from '../pixelIcons';
  import PixelIcon from './PixelIcon.svelte';
  import './Banner.css';

  interface BannerProps {
    pixel: PixelIconName;
    tone?: 'accent' | 'lumis' | 'warning';
    children: Snippet;
    actions?: Snippet;
  }

  const { pixel, tone = 'accent', children, actions }: BannerProps = $props();
</script>

<div class={cx('ui-banner', `ui-banner--${tone}`)} role="status">
  <PixelIcon name={pixel} size={22} />
  <div class="ui-banner__text">{@render children()}</div>
  {#if actions}
    <div class="ui-banner__actions">{@render actions()}</div>
  {/if}
</div>
