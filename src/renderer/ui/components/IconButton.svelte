<script lang="ts">
  import type { ButtonSize } from '../button';
  import { cx } from '../cx';
  import type { GlyphName } from '../glyphs';
  import Glyph from './Glyph.svelte';
  import './Button.css';

  interface IconButtonProps {
    glyph: GlyphName;
    label: string;
    onclick?: (event: MouseEvent) => void;
    tone?: 'default' | 'danger';
    size?: ButtonSize;
    expanded?: boolean;
    controls?: string;
    hasPopup?: 'menu' | 'dialog';
    class?: string;
  }

  const {
    glyph,
    label,
    onclick,
    tone = 'default',
    size = 'md',
    expanded,
    controls,
    hasPopup,
    class: className,
  }: IconButtonProps = $props();
</script>

<button
  type="button"
  class={cx('ui-icon-button', `ui-icon-button--${size}`, tone === 'danger' && 'ui-icon-button--danger', className)}
  aria-label={label}
  title={label}
  aria-expanded={expanded}
  aria-controls={controls}
  aria-haspopup={hasPopup}
  {onclick}
>
  <Glyph name={glyph} size={size === 'sm' ? 14 : 16} />
</button>
