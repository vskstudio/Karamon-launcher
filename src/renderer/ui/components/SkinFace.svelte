<script lang="ts">
  import { cx } from '../cx';
  import Glyph from './Glyph.svelte';
  import './SkinFace.css';

  interface SkinFaceProps {
    skinUrl: string | null | undefined;
    fallbackUrl?: string | null;
    size?: number;
    ring?: boolean;
    class?: string;
  }

  const { skinUrl, fallbackUrl, size = 24, ring = false, class: className }: SkinFaceProps = $props();
  let fallbackFailed = $state(false);
  const layer = $derived(`url("${skinUrl}")`);
</script>

{#if skinUrl}
  <span
    class={cx('ui-skin-face', ring && 'ui-skin-face--ring', className)}
    style:--face="{size}px"
    style:background-image="{layer}, {layer}"
    aria-hidden="true"
  ></span>
{:else}
  <span
    class={cx('ui-skin-face', 'ui-skin-face--empty', ring && 'ui-skin-face--ring', className)}
    style:--face="{size}px"
    aria-hidden="true"
  >
    {#if fallbackUrl && !fallbackFailed}
      <img src={fallbackUrl} alt="" width={size} height={size} onerror={() => (fallbackFailed = true)} />
    {:else}
      <Glyph name="user" size={Math.round(size * 0.6)} />
    {/if}
  </span>
{/if}
