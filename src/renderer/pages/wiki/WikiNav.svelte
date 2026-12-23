<script lang="ts">
  import { navigate } from '../../state/navigation';
  import { loadWikiIndex, wikiIndex } from '../../state/wiki';
  import { Button, cx, PixelIcon, Spinner, TextField } from '../../ui';
  import { filterGroups } from './filterGroups';
  import WikiIcon from './WikiIcon.svelte';
  import { openWikiPage } from './wikiLinks';

  interface WikiNavProps {
    activeSlug: string | null;
  }

  const { activeSlug }: WikiNavProps = $props();
  let query = $state('');
  let list: HTMLDivElement;
  const index = $derived(wikiIndex.value);
  const groups = $derived(index.status === 'ready' ? filterGroups(index.data, query) : []);

  $effect(() => {
    if (activeSlug === null || index.status !== 'ready') return;
    list.querySelector('[aria-current="page"]')?.scrollIntoView({ block: 'nearest' });
  });
</script>

<nav class="wiki-nav" aria-label="Pages du wiki">
  <TextField
    type="search"
    label="Chercher dans le wiki"
    hideLabel
    placeholder="Rechercher"
    value={query}
    oninput={(value) => (query = value)}
    class="wiki-nav__search"
  />
  <button
    type="button"
    class={cx('wiki-nav__item', 'wiki-nav__home', activeSlug === null && 'is-active')}
    aria-current={activeSlug === null ? 'page' : undefined}
    onclick={() => navigate('wiki')}
  >
    <PixelIcon name="spellbook" size={18} />
    <span class="wiki-nav__title">Accueil du wiki</span>
  </button>
  <div bind:this={list} class="wiki-nav__list">
    {#if index.status === 'loading' || index.status === 'idle'}
      <div class="wiki-nav__state">
        <Spinner size={20} label="Chargement du sommaire" />
      </div>
    {:else if index.status === 'error'}
      <div class="wiki-nav__state">
        <p>Sommaire indisponible hors ligne.</p>
        <Button size="sm" glyph="refresh" onclick={() => void loadWikiIndex(true)}>Réessayer</Button>
      </div>
    {:else if groups.length === 0}
      <p class="wiki-nav__empty">Aucune page ne correspond.</p>
    {/if}
    {#each groups as group (group.name)}
      <div class="wiki-nav__group">
        <h2 class="wiki-nav__heading">{group.name}</h2>
        <ul class="wiki-nav__pages">
          {#each group.pages as page (page.slug)}
            {const active = $derived(page.slug === activeSlug)}
            <li>
              <button
                type="button"
                class={cx('wiki-nav__item', active && 'is-active')}
                aria-current={active ? 'page' : undefined}
                onclick={() => openWikiPage(page.slug)}
              >
                <WikiIcon src={page.icon} size={18} />
                <span class="wiki-nav__title">{page.title}</span>
              </button>
            </li>
          {/each}
        </ul>
      </div>
    {/each}
  </div>
</nav>
