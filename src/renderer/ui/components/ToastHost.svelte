<script lang="ts">
  import { cx } from '../cx';
  import { dismissToast, toasts } from '../toast';
  import StatusDot from './StatusDot.svelte';
  import './ToastHost.css';

  const toneDot = { success: 'success', error: 'danger', info: 'accent' } as const;
</script>

<div class="ui-toasts" role="status" aria-live="polite">
  {#each toasts.value as item (item.id)}
    <button type="button" class={cx('ui-toast', 'surface', `ui-toast--${item.tone}`)} onclick={() => dismissToast(item.id)}>
      <StatusDot tone={toneDot[item.tone]} />
      <span>{item.text}</span>
    </button>
  {/each}
</div>
