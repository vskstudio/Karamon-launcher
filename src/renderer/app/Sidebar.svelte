<script lang="ts">
  import { api } from '../state/api';
  import { routeBadges } from '../state/badges';
  import { consoleOpen, toggleConsole } from '../state/console';
  import { links } from '../state/links';
  import { location, navigate } from '../state/navigation';
  import { Badge, cx, Glyph, PixelIcon } from '../ui';
  import { destinations, sections } from './destinations';
  import ServerCard from './ServerCard.svelte';
</script>

<nav class="sidebar" aria-label="Navigation principale">
  {#each sections as section (section.id)}
    <div class="sidebar__section">
      <div class="sidebar__heading">{section.label}</div>
      {#each destinations.filter((destination) => destination.section === section.id) as destination (destination.id)}
        {const badge = $derived(routeBadges.value[destination.id])}
        {const active = $derived(location.value.page === destination.id)}
        <button
          type="button"
          class={cx('sidebar__item', active && 'is-active')}
          aria-current={active ? 'page' : undefined}
          onclick={() => navigate(destination.id)}
        >
          <PixelIcon name={destination.pixel} size={24} />
          <span class="sidebar__label">{destination.label}</span>
          {#if badge}<Badge tone={/^\d+$/.test(badge) ? 'accent' : 'gold'}>{badge}</Badge>{/if}
        </button>
      {/each}
    </div>
  {/each}
  <div class="sidebar__spacer"></div>
  <ServerCard />
  <div class="sidebar__footer">
    <button type="button" class="sidebar__link" onclick={() => void api.openExternal(links.site)}>
      <PixelIcon name="globe" size={16} />
      Site
    </button>
    <button type="button" class="sidebar__link" onclick={() => void api.openExternal(links.discord)}>
      <PixelIcon name="bubble" size={16} />
      Discord
    </button>
    <button type="button" class="sidebar__link" aria-expanded={consoleOpen.value} onclick={toggleConsole}>
      <Glyph name="terminal" size={16} />
      Console
    </button>
  </div>
</nav>
