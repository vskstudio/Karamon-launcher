<script lang="ts">
  import { lastStatus } from '../../state/console';
  import { packInfo } from '../../state/content';
  import { activeClient } from '../../state/gameClient';
  import { serverState } from '../../state/server';
  import { activeAccount } from '../../state/session';
  import { activeTask, gameOpening, gameRunning, play, playError, playJava, taskProgress } from '../../state/tasks';
  import { Glyph } from '../../ui';
  import { pushOverlayLayer } from '../../ui/overlayStack';
  import ClientSwitch from './ClientSwitch.svelte';
  import CloseOnStart from './CloseOnStart.svelte';
  import HomeDrawer from './HomeDrawer.svelte';
  import { playState } from './playState';
  import SeasonLink from './SeasonLink.svelte';

  const drawerId = $props.id();
  let open = $state(false);
  let block: HTMLElement;
  let menuButton: HTMLElement;

  const pack = $derived(packInfo.value);
  const { kind, label, status } = $derived(
    playState({
      task: activeTask.value,
      progress: taskProgress.value,
      lastStatus: lastStatus.value,
      error: playError.value,
      running: gameRunning.value,
      opening: gameOpening.value,
      signedIn: activeAccount.value !== null,
      server: serverState.value,
      outdatedPack: pack?.upToDate === false ? pack.version : null,
    }),
  );
  const busy = $derived(kind === 'busy');
  const offersJava = $derived(kind === 'error' && activeClient.value === 'horizon');

  function close(): void {
    open = false;
    menuButton.focus();
  }

  function closeFromOutside({ target }: PointerEvent): void {
    if (open && target instanceof Node && !block.contains(target)) open = false;
  }

  $effect(() => (open ? pushOverlayLayer(close) : undefined));
</script>

<svelte:document onpointerdown={closeFromOutside} />

<div class="home-play" bind:this={block}>
  <SeasonLink />
  <p class="home-play__status" role="status">{status}</p>
  <ClientSwitch />
  <div class="home-play__actions">
    <button
      type="button"
      class="home-play__button is-{kind}"
      style:--progress={busy ? `${taskProgress.value}%` : undefined}
      disabled={busy}
      aria-busy={busy || undefined}
      onclick={() => void play()}
    >
      {label}
    </button>
    <button
      bind:this={menuButton}
      type="button"
      class="home-play__menu"
      aria-label="Menu"
      aria-expanded={open}
      aria-controls={drawerId}
      onclick={() => (open = !open)}
    >
      <Glyph name="menu" size={24} strokeWidth={1.75} />
    </button>
  </div>
  {#if offersJava}
    <button type="button" class="home-play__java" onclick={() => void playJava()}>Jouer avec le client Java</button>
  {/if}
  {#if open}<HomeDrawer id={drawerId} onclose={close} />{/if}
  <CloseOnStart />
</div>
