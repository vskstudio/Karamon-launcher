<script lang="ts">
  import type { Snippet } from 'svelte';
  import { pushOverlayLayer, raiseToBody } from '../overlayStack';
  import './Menu.css';

  interface MenuProps {
    open: boolean;
    onclose: () => void;
    anchor: HTMLElement | null;
    label: string;
    id?: string;
    width?: number;
    children: Snippet;
  }

  const GAP = 6;
  const WINDOW_MARGIN = 8;
  const MENU_ITEMS = '[role="menuitem"], [role="menuitemradio"]';

  const { open, onclose, anchor, label, id, width = 300, children }: MenuProps = $props();

  function placeUnder(button: HTMLElement): { top: number; left: number; maxHeight: number } {
    const rect = button.getBoundingClientRect();
    const left = Math.max(WINDOW_MARGIN, Math.min(rect.right - width, window.innerWidth - width - WINDOW_MARGIN));
    const top = rect.bottom + GAP;
    return { top, left, maxHeight: window.innerHeight - top - WINDOW_MARGIN };
  }

  function showAboveEverything(menu: HTMLElement): () => void {
    const button = anchor;
    const lower = raiseToBody(menu);
    menu.querySelector<HTMLElement>(MENU_ITEMS)?.focus();
    const popLayer = pushOverlayLayer(() => onclose());
    const closeFromOutside = (event: PointerEvent): void => {
      const target = event.target as Node;
      if (!menu.contains(target) && !button?.contains(target)) onclose();
    };
    document.addEventListener('pointerdown', closeFromOutside, true);
    return () => {
      lower();
      popLayer();
      document.removeEventListener('pointerdown', closeFromOutside, true);
      if (document.activeElement === document.body) button?.focus();
    };
  }

  function moveBetweenItems(event: KeyboardEvent & { currentTarget: HTMLElement }): void {
    if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
    event.preventDefault();
    const items = [...event.currentTarget.querySelectorAll<HTMLElement>(MENU_ITEMS)];
    const index = items.indexOf(document.activeElement as HTMLElement);
    const next = event.key === 'ArrowDown' ? (index + 1) % items.length : (index - 1 + items.length) % items.length;
    items[next]?.focus();
  }
</script>

{#if open && anchor}
  {const position = $derived(placeUnder(anchor))}
  <div
    {id}
    class="ui-menu surface"
    role="menu"
    tabindex="-1"
    aria-label={label}
    style:top="{position.top}px"
    style:left="{position.left}px"
    style:width="{width}px"
    style:max-height="{position.maxHeight}px"
    onkeydown={moveBetweenItems}
    {@attach showAboveEverything}
  >
    {@render children()}
  </div>
{/if}
