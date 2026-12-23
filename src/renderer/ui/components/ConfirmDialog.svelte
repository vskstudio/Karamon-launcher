<script lang="ts">
  import type { Content } from '../content';
  import Button from './Button.svelte';
  import Dialog from './Dialog.svelte';

  interface ConfirmDialogProps {
    open: boolean;
    title: string;
    description: Content;
    confirmLabel: string;
    onconfirm: () => Promise<void> | void;
    onclose: () => void;
    danger?: boolean;
  }

  const { open, title, description, confirmLabel, onconfirm, onclose, danger = false }: ConfirmDialogProps = $props();
  let busy = $state(false);

  async function confirm(): Promise<void> {
    busy = true;
    try {
      await onconfirm();
    } finally {
      busy = false;
    }
    onclose();
  }

  function closeUnlessBusy(): void {
    if (!busy) onclose();
  }
</script>

<Dialog {open} onclose={closeUnlessBusy} {title} {description} size="sm" role="alertdialog">
  {#snippet footer()}
    <Button variant="ghost" onclick={onclose} disabled={busy}>Annuler</Button>
    <Button variant={danger ? 'danger' : 'primary'} loading={busy} onclick={() => void confirm()}>{confirmLabel}</Button>
  {/snippet}
</Dialog>
