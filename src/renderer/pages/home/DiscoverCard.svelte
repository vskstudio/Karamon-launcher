<script lang="ts">
  import market from '../../assets/art/backdrop_market.webp';
  import ile from '../../assets/art/ile.webp';
  import menuK from '../../assets/art/menu-k.webp';
  import spawn from '../../assets/art/spawn.webp';
  import { navigate } from '../../state/navigation';
  import { cx, Glyph } from '../../ui';

  interface Slide {
    slug: string;
    title: string;
    image: string;
  }

  interface Tab {
    label: string;
    lines: { title: string; open: () => void }[];
  }

  const menuSlide: Slide = { slug: 'menu-k', title: 'Le menu K', image: menuK };
  const slides: Slide[] = [
    { slug: 'mondes', title: 'Les mondes', image: spawn },
    menuSlide,
    { slug: 'iles', title: 'Ton île', image: ile },
    { slug: 'boutique', title: 'Boutique et grades', image: market },
  ];

  const guides: Tab = {
    label: 'Guides',
    lines: [
      { title: 'Bien débuter', open: () => navigate('wiki', 'bien-debuter') },
      { title: 'Commandes utiles', open: () => navigate('wiki', 'commandes') },
    ],
  };
  const tabs: Tab[] = [
    guides,
    {
      label: 'À découvrir',
      lines: [
        { title: 'Arènes et badges', open: () => navigate('wiki', 'arenes') },
        { title: 'Pass Karamon', open: () => navigate('shop') },
      ],
    },
  ];

  let slide = $state.raw(menuSlide);
  let tab = $state.raw(guides);
</script>

<section class="home-card" aria-label="Découvrir Karamon">
  <div class="home-banner">
    <img class="home-banner__art" src={slide.image} alt="" />
    <button type="button" class="home-banner__title" onclick={() => navigate('wiki', slide.slug)}>{slide.title}</button>
    <div class="home-banner__dots" role="group" aria-label="Choisir une image">
      {#each slides as choice (choice.slug)}
        <button
          type="button"
          class={cx('home-banner__dot', choice === slide && 'is-selected')}
          aria-label={choice.title}
          aria-pressed={choice === slide}
          onclick={() => (slide = choice)}
        ></button>
      {/each}
    </div>
  </div>
  <div class="home-tabs" role="group" aria-label="Raccourcis">
    {#each tabs as choice (choice.label)}
      <button
        type="button"
        class={cx('home-tabs__tab', choice === tab && 'is-active')}
        aria-pressed={choice === tab}
        onclick={() => (tab = choice)}
      >
        {choice.label}
      </button>
    {/each}
  </div>
  <div class="home-lines">
    {#each tab.lines as { title, open } (title)}
      <button type="button" class="home-lines__item" onclick={open}>
        {title}
        <Glyph name="chevronRight" size={16} />
      </button>
    {/each}
  </div>
</section>
