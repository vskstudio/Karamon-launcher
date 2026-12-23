<script lang="ts">
  import type { Snippet } from 'svelte';
  import { cx } from '../cx';
  import Glyph from './Glyph.svelte';
  import './Controls.css';

  interface CheckboxProps {
    checked: boolean;
    onchange: (checked: boolean) => void;
    children: Snippet;
    disabled?: boolean;
  }

  const { checked, onchange, children, disabled = false }: CheckboxProps = $props();
</script>

<button
  type="button"
  role="checkbox"
  class={cx('ui-checkbox', checked && 'is-on')}
  aria-checked={checked}
  {disabled}
  onclick={() => onchange(!checked)}
>
  <span class="ui-checkbox__box" aria-hidden="true">
    {#if checked}<Glyph name="check" size={12} strokeWidth={3} />{/if}
  </span>
  <span class="ui-checkbox__label">{@render children()}</span>
</button>
