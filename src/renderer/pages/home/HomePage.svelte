<script lang="ts">
  import { onMount } from 'svelte';
  import { loadPackInfo } from '../../state/content';
  import { Page } from '../../ui';
  import HomeArt from './HomeArt.svelte';
  import HomeCards from './HomeCards.svelte';
  import HomeHeader from './HomeHeader.svelte';
  import PlayBlock from './PlayBlock.svelte';
  import './home.css';

  onMount(() => void loadPackInfo());
</script>

<Page label="Accueil" scroll={false} padded={false} class="home">
  <HomeArt />
  <div class="home__veil" aria-hidden="true"></div>
  <HomeHeader />
  <HomeCards />
  <PlayBlock />
</Page>
