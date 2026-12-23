<script lang="ts">
  import { navigate } from '../../state/navigation';
  import { countdownTo, currentSeason, formatCountdown, now } from '../../state/season';

  const countdown = $derived(countdownTo(currentSeason.endsAt, now.value));
</script>

{#if countdown}
  <button type="button" class="home-play__season" onclick={() => navigate('wiki', currentSeason.wikiSlug)}>
    Fin de la {currentSeason.name.toLowerCase()} dans {formatCountdown(countdown)}
  </button>
{/if}
