<script lang="ts">
  import { prefersReducedMotion } from 'svelte/motion';
  import christmas from '../../assets/art/accueil-noel.webp';
  import poster from '../../assets/art/accueil.webp';
  import loop from '../../assets/art/accueil.mp4';
  import { gameRunning } from '../../state/tasks';
  import { windowVisible } from '../../state/window';
  import { artMode } from './artMode';
  import { canPlayLoop, loopSource } from './loopSource';
  import { isChristmas } from './playState';

  const CHRISTMAS_SCENE = false;

  let video = $state<HTMLVideoElement | null>(null);
  let source = $state<string | null>(null);
  let failed = $state(!canPlayLoop());
  let hidden = $state(document.hidden);
  const mode = $derived(
    artMode({ failed, reduced: prefersReducedMotion.current, hidden: hidden || !windowVisible.value, running: gameRunning.value }),
  );
  const still = $derived(mode === 'still');

  function giveUpOnVideo(): void {
    failed = true;
  }

  function loadLoop(): () => void {
    let url: string | null = null;
    let left = false;
    const release = () => {
      if (url?.startsWith('blob:')) URL.revokeObjectURL(url);
    };
    void loopSource(loop).then((ready) => {
      url = ready;
      if (left) release();
      else source = ready;
    }, giveUpOnVideo);
    return () => {
      left = true;
      release();
      source = null;
    };
  }

  $effect(() => (still ? undefined : loadLoop()));

  $effect(() => {
    if (mode === 'playing') void video?.play().catch(() => undefined);
    else video?.pause();
  });
</script>

<svelte:document onvisibilitychange={() => (hidden = document.hidden)} />

{#if CHRISTMAS_SCENE && isChristmas(new Date())}
  <img class="home__art" src={christmas} alt="" />
{:else}
  <img class="home__art" src={poster} alt="" />
  {#if !still && source}
    <video
      bind:this={video}
      class="home__art"
      src={source}
      muted
      loop
      playsinline
      disablepictureinpicture
      tabindex="-1"
      aria-hidden="true"
      onerror={giveUpOnVideo}
    ></video>
  {/if}
{/if}
