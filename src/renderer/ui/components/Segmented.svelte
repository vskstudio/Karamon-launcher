<script lang="ts" generics="T extends string">
  import type { SegmentedItem } from '../choices';
  import { cx } from '../cx';
  import PixelIcon from './PixelIcon.svelte';
  import './Segmented.css';

  interface SegmentedProps {
    items: readonly SegmentedItem<T>[];
    value: T;
    onchange: (value: T) => void;
    label: string;
    role?: 'tablist' | 'radiogroup';
    size?: 'sm' | 'md';
    class?: string;
  }

  const { items, value, onchange, label, role = 'radiogroup', size = 'md', class: className }: SegmentedProps = $props();
  const isTabs = $derived(role === 'tablist');

  function moveSelection(event: KeyboardEvent & { currentTarget: HTMLElement }, index: number): void {
    const step = event.key === 'ArrowRight' ? 1 : event.key === 'ArrowLeft' ? -1 : 0;
    const edge = event.key === 'Home' ? 0 : event.key === 'End' ? items.length - 1 : null;
    if (step === 0 && edge === null) return;
    event.preventDefault();
    const next = edge ?? (index + step + items.length) % items.length;
    const target = items[next];
    if (!target) return;
    const buttons = event.currentTarget.parentElement?.querySelectorAll<HTMLButtonElement>(':scope > button');
    onchange(target.value);
    buttons?.[next]?.focus();
  }
</script>

<div class={cx('ui-segmented', 'surface', 'surface--inset', `ui-segmented--${size}`, className)} {role} aria-label={label}>
  {#each items as item, index (item.value)}
    {const selected = $derived(item.value === value)}
    <button
      type="button"
      role={isTabs ? 'tab' : 'radio'}
      class={cx('ui-segmented__item', selected && 'is-selected')}
      aria-selected={isTabs ? selected : undefined}
      aria-checked={isTabs ? undefined : selected}
      aria-controls={item.controls}
      tabindex={selected ? 0 : -1}
      onclick={() => onchange(item.value)}
      onkeydown={(event) => moveSelection(event, index)}
    >
      {#if item.pixel}<PixelIcon name={item.pixel} size={16} />{/if}
      <span>{item.label}</span>
      {@render item.badge?.()}
    </button>
  {/each}
</div>
