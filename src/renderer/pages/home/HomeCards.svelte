<script module lang="ts">
  let folded = $state(false);
</script>

<script lang="ts">
  import { Glyph } from '../../ui';
  import DiscoverCard from './DiscoverCard.svelte';
  import ProfileCard from './ProfileCard.svelte';

  const cardsId = $props.id();
</script>

<button
  type="button"
  class="home__fold"
  aria-label={folded ? 'Afficher les cartes' : 'Replier les cartes'}
  aria-expanded={!folded}
  aria-controls={cardsId}
  onclick={() => (folded = !folded)}
>
  <Glyph name={folded ? 'chevronRight' : 'chevronLeft'} size={26} />
</button>
<aside id={cardsId} class="home__cards" aria-label="Découverte et profil" hidden={folded}>
  <DiscoverCard />
  <ProfileCard />
</aside>
