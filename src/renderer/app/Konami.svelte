<script lang="ts">
  import { PixelIcon } from '../ui';

  const SEQUENCE = ['ArrowUp', 'ArrowUp', 'ArrowDown', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'ArrowLeft', 'ArrowRight', 'b', 'a'];
  const FLIGHT_MS = 1800;

  let flights = $state(0);
  let progress = 0;

  function followSequence(event: KeyboardEvent): void {
    const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
    if (key !== SEQUENCE[progress]) {
      progress = key === SEQUENCE[0] ? 1 : 0;
      return;
    }
    progress += 1;
    if (progress < SEQUENCE.length) return;
    progress = 0;
    flights += 1;
  }

  $effect(() => {
    if (flights === 0) return;
    const timer = setTimeout(() => (flights = 0), FLIGHT_MS);
    return () => clearTimeout(timer);
  });
</script>

<svelte:window onkeydown={followSequence} />

{#if flights > 0}
  <div class="konami" aria-hidden="true">
    {#key flights}
      <span class="konami__ball"><PixelIcon name="pokeball" size={96} /></span>
    {/key}
  </div>
{/if}
