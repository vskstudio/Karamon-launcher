<script lang="ts">
  import { countdownTo, currentSeason, formatCountdown, now } from '../../state/season';
  import { Glyph, PixelIcon } from '../../ui';
  import { openWikiPage } from './wikiLinks';

  const countdown = $derived(countdownTo(currentSeason.endsAt, now.value));
</script>

{#if countdown}
  <button type="button" class="wiki-home__season surface surface--lumis" onclick={() => openWikiPage(currentSeason.wikiSlug)}>
    <PixelIcon name="calendar" size={32} />
    <span class="wiki-home__season-text">
      <span class="ui-eyebrow wiki-home__season-eyebrow">{currentSeason.name}</span>
      <strong>Ce qui se passe à la fin de la saison</strong>
      <span>Encore <span class="mono">{formatCountdown(countdown)}</span> pour récupérer tes récompenses.</span>
    </span>
    <Glyph name="chevronRight" size={18} />
  </button>
{/if}
