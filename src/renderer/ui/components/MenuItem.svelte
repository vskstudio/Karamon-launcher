<script lang="ts">
  import type { Snippet } from 'svelte';
  import { cx } from '../cx';
  import type { GlyphName } from '../glyphs';
  import Glyph from './Glyph.svelte';
  import './Menu.css';

  interface MenuItemProps {
    children: Snippet;
    onselect: () => void;
    leading?: Snippet;
    glyph?: GlyphName;
    trailing?: Snippet;
    tone?: 'default' | 'danger';
    checked?: boolean;
  }

  const { children, onselect, leading, glyph, trailing, tone = 'default', checked }: MenuItemProps = $props();
</script>

<button
  type="button"
  role={checked === undefined ? 'menuitem' : 'menuitemradio'}
  aria-checked={checked}
  class={cx('ui-menu__item', tone === 'danger' && 'ui-menu__item--danger')}
  onclick={onselect}
>
  <span class="ui-menu__leading">
    {#if leading}{@render leading()}{:else if glyph}<Glyph name={glyph} size={16} />{/if}
  </span>
  <span class="ui-menu__text">{@render children()}</span>
  {@render trailing?.()}
  {#if checked}<Glyph name="check" size={16} class="ui-menu__check" />{/if}
</button>
