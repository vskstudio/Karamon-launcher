<script lang="ts">
  import { HORIZON_PITCH } from '../../../shared/GameClient';
  import { activeClient, chooseClient, isOffline } from '../../state/gameClient';
  import { horizon } from '../../state/horizon';
  import { gameRunning, isBusy } from '../../state/tasks';
  import { toast } from '../../ui';
  import { clientNote } from './clientNote';

  const noteId = $props.id();
  const client = $derived(activeClient.value);
  const onHorizon = $derived(client === 'horizon');
  const note = $derived(clientNote({ client, offline: isOffline.value, installed: horizon.value.installed, running: gameRunning.value }));

  async function toggle(): Promise<void> {
    try {
      await chooseClient(onHorizon ? 'java' : 'horizon');
    } catch (error) {
      toast(error instanceof Error ? error.message : String(error), 'error');
    }
  }
</script>

{#if horizon.value.available}
  <div class="home-client">
    <p id={noteId} class="home-client__note">
      <span>{HORIZON_PITCH}</span>
      {#if note}<span>{note}</span>{/if}
    </p>
    <button
      type="button"
      role="switch"
      class="home-client__toggle"
      aria-label="Jouer avec Horizon (recommandé)"
      aria-checked={onHorizon}
      aria-describedby={noteId}
      disabled={isOffline.value || isBusy.value}
      onclick={() => void toggle()}
    >
      <span class={onHorizon ? undefined : 'is-active'}>Java</span>
      <span class="home-play__switch" aria-hidden="true"></span>
      <span class={onHorizon ? 'is-active' : undefined}>Horizon</span>
      <small>Recommandé</small>
    </button>
  </div>
{/if}
