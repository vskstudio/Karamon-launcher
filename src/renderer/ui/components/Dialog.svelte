<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { Content as DialogContent } from '../content';
  import { cx } from '../cx';
  import { openModalLayer } from '../overlayStack';
  import Content from './Content.svelte';
  import IconButton from './IconButton.svelte';
  import './Dialog.css';

  interface DialogProps {
    open: boolean;
    onclose: () => void;
    title: DialogContent;
    description?: DialogContent | undefined;
    children?: Snippet;
    footer?: Snippet | undefined;
    hero?: Snippet;
    size?: 'sm' | 'md' | 'lg';
    dismissible?: boolean;
    role?: 'dialog' | 'alertdialog';
  }

  const {
    open,
    onclose,
    title,
    description,
    children,
    footer,
    hero,
    size = 'md',
    dismissible = true,
    role = 'dialog',
  }: DialogProps = $props();
  const id = $props.id();
  const titleId = `${id}-title`;
  const descriptionId = `${id}-description`;

  function dismiss(): void {
    if (dismissible) onclose();
  }

  function dismissFromScrim(event: MouseEvent): void {
    if (event.target === event.currentTarget) dismiss();
  }

  function showAboveEverything(scrim: HTMLElement): () => void {
    return openModalLayer(scrim, dismiss);
  }
</script>

{#if open}
  <div class="ui-dialog-scrim" role="presentation" onmousedown={dismissFromScrim} {@attach showAboveEverything}>
    <div
      class={cx('ui-dialog', 'surface', `ui-dialog--${size}`)}
      {role}
      aria-modal="true"
      aria-labelledby={titleId}
      aria-describedby={description ? descriptionId : undefined}
      tabindex="-1"
    >
      {#if hero}<div class="ui-dialog__hero">{@render hero()}</div>{/if}
      {#if dismissible}
        <IconButton glyph="close" label="Fermer" size="sm" class="ui-dialog__close" onclick={onclose} />
      {/if}
      <div class="ui-dialog__body">
        <h2 id={titleId} class="ui-dialog__title"><Content content={title} /></h2>
        {#if description}
          <p id={descriptionId} class="ui-dialog__description"><Content content={description} /></p>
        {/if}
        {@render children?.()}
      </div>
      {#if footer}<footer class="ui-dialog__footer">{@render footer()}</footer>{/if}
    </div>
  </div>
{/if}
