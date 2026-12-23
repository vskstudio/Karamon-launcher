<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { ButtonSize, ButtonVariant } from '../button';
  import { cx } from '../cx';
  import type { GlyphName } from '../glyphs';
  import type { PixelIconName } from '../pixelIcons';
  import Glyph from './Glyph.svelte';
  import PixelIcon from './PixelIcon.svelte';
  import Spinner from './Spinner.svelte';
  import './Button.css';

  interface ButtonProps {
    children?: Snippet;
    variant?: ButtonVariant;
    size?: ButtonSize;
    glyph?: GlyphName | undefined;
    pixel?: PixelIconName | undefined;
    trailing?: Snippet;
    loading?: boolean;
    disabled?: boolean;
    full?: boolean;
    label?: string;
    describedBy?: string;
    type?: 'button' | 'submit';
    onclick?: (event: MouseEvent) => void;
    element?: HTMLButtonElement | null;
    class?: string;
  }

  let {
    children,
    variant = 'secondary',
    size = 'md',
    glyph,
    pixel,
    trailing,
    loading = false,
    disabled = false,
    full = false,
    label,
    describedBy,
    type = 'button',
    onclick,
    element = $bindable(null),
    class: className,
  }: ButtonProps = $props();

  const iconSize = $derived(size === 'sm' ? 14 : 16);
</script>

<button
  bind:this={element}
  {type}
  class={cx('ui-button', `ui-button--${variant}`, `ui-button--${size}`, full && 'ui-button--full', className)}
  disabled={disabled || loading}
  aria-busy={loading || undefined}
  aria-label={label}
  aria-describedby={describedBy}
  {onclick}
>
  {#if loading}
    <Spinner size={14} />
  {:else}
    {#if glyph}<Glyph name={glyph} size={iconSize} />{/if}
    {#if pixel}<PixelIcon name={pixel} size={iconSize} />{/if}
  {/if}
  {#if children}<span class="ui-button__label">{@render children()}</span>{/if}
  {@render trailing?.()}
</button>
