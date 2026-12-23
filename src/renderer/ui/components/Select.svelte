<script lang="ts" generics="T extends string">
  import type { SelectItem } from '../choices';
  import { cx } from '../cx';
  import Glyph from './Glyph.svelte';
  import Menu from './Menu.svelte';
  import MenuItem from './MenuItem.svelte';
  import './Select.css';

  interface SelectProps {
    items: readonly SelectItem<T>[];
    value: T;
    onchange: (value: T) => void;
    label: string;
    describedBy?: string;
    placeholder?: string;
    menuWidth?: number;
    class?: string;
  }

  const { items, value, onchange, label, describedBy, placeholder = '…', menuWidth = 320, class: className }: SelectProps = $props();
  const id = $props.id();
  const labelId = `${id}-label`;
  const menuId = `${id}-menu`;
  const valueId = `${id}-value`;
  let open = $state(false);
  let anchor = $state<HTMLElement | null>(null);
  const current = $derived(items.find((item) => item.value === value));

  function choose(chosen: T): void {
    open = false;
    if (chosen !== value) onchange(chosen);
  }
</script>

<span id={labelId} class="visually-hidden">{label}</span>
<button
  bind:this={anchor}
  type="button"
  class={cx('ui-select', 'surface', 'surface--inset', className)}
  aria-haspopup="menu"
  aria-expanded={open}
  aria-controls={open ? menuId : undefined}
  aria-labelledby="{labelId} {valueId}"
  aria-describedby={describedBy}
  onclick={() => (open = !open)}
>
  <span id={valueId} class="ui-select__value">{current?.label ?? placeholder}</span>
  <Glyph name="chevronDown" size={14} class="ui-select__chevron" />
</button>
<Menu {open} onclose={() => (open = false)} {anchor} {label} id={menuId} width={menuWidth}>
  {#each items as item (item.value)}
    <MenuItem onselect={() => choose(item.value)}>
      {item.label}
      {#snippet trailing()}
        {#if item.value === value}<Glyph name="check" size={16} class="ui-select__check" />{/if}
      {/snippet}
    </MenuItem>
  {/each}
</Menu>
