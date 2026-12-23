<script lang="ts">
  import { destinations } from '../../app/destinations';
  import { routeBadges } from '../../state/badges';
  import { toggleConsole } from '../../state/console';
  import { navigate } from '../../state/navigation';
  import { Badge } from '../../ui';

  interface HomeDrawerProps {
    id: string;
    onclose: () => void;
  }

  const { id: drawerId, onclose }: HomeDrawerProps = $props();

  function closeThen(action: () => void): void {
    onclose();
    action();
  }
</script>

<nav id={drawerId} class="home-card home-drawer" aria-label="Navigation principale">
  {#each destinations as { id, label } (id)}
    {const badge = $derived(routeBadges.value[id])}
    <button
      type="button"
      class="home-drawer__item"
      aria-current={id === 'home' ? 'page' : undefined}
      onclick={() => closeThen(() => navigate(id))}
    >
      {label}
      {#if badge}<Badge tone={/^\d+$/.test(badge) ? 'accent' : 'gold'}>{badge}</Badge>{/if}
    </button>
  {/each}
  <button type="button" class="home-drawer__item" onclick={() => closeThen(toggleConsole)}>Console</button>
</nav>
