import { signal } from '@preact/signals';
import { useState } from 'preact/hooks';
import market from '../../assets/art/backdrop_market.webp';
import ile from '../../assets/art/ile.webp';
import menuK from '../../assets/art/menu-k.webp';
import spawn from '../../assets/art/spawn.webp';
import { navigate } from '../../state/navigation';
import { cx, Glyph } from '../../ui';
import { ProfileCard } from './ProfileCard';

const slides = [
  { slug: 'mondes', title: 'Les mondes', image: spawn },
  { slug: 'menu-k', title: 'Le menu K', image: menuK },
  { slug: 'iles', title: 'Ton île', image: ile },
  { slug: 'boutique', title: 'Boutique et grades', image: market },
] as const;

const tabs = [
  {
    label: 'Guides',
    lines: [
      { title: 'Bien débuter', open: () => navigate('wiki', 'bien-debuter') },
      { title: 'Commandes utiles', open: () => navigate('wiki', 'commandes') },
    ],
  },
  {
    label: 'À découvrir',
    lines: [
      { title: 'Arènes et badges', open: () => navigate('wiki', 'arenes') },
      { title: 'Pass Karamon', open: () => navigate('shop') },
    ],
  },
] as const;

const folded = signal(false);

function DiscoverCard() {
  const [slideIndex, setSlideIndex] = useState<0 | 1 | 2 | 3>(1);
  const [tabIndex, setTabIndex] = useState<0 | 1>(0);
  const slide = slides[slideIndex];
  return (
    <section class="home-card" aria-label="Découvrir Karamon">
      <div class="home-banner">
        <img class="home-banner__art" src={slide.image} alt="" />
        <button type="button" class="home-banner__title" onClick={() => navigate('wiki', slide.slug)}>
          {slide.title}
        </button>
        <div class="home-banner__dots" role="group" aria-label="Choisir une image">
          {slides.map(({ slug, title }, index) => (
            <button
              key={slug}
              type="button"
              class={cx('home-banner__dot', index === slideIndex && 'is-selected')}
              aria-label={title}
              aria-pressed={index === slideIndex}
              onClick={() => setSlideIndex(index as 0 | 1 | 2 | 3)}
            />
          ))}
        </div>
      </div>
      <div class="home-tabs" role="group" aria-label="Raccourcis">
        {tabs.map(({ label }, index) => (
          <button
            key={label}
            type="button"
            class={cx('home-tabs__tab', index === tabIndex && 'is-active')}
            aria-pressed={index === tabIndex}
            onClick={() => setTabIndex(index as 0 | 1)}
          >
            {label}
          </button>
        ))}
      </div>
      <div class="home-lines">
        {tabs[tabIndex].lines.map(({ title, open }) => (
          <button key={title} type="button" class="home-lines__item" onClick={open}>
            {title}
            <Glyph name="chevronRight" size={16} />
          </button>
        ))}
      </div>
    </section>
  );
}

export function HomeCards() {
  const hidden = folded.value;
  return (
    <>
      <button
        type="button"
        class="home__fold"
        aria-label={hidden ? 'Afficher les cartes' : 'Replier les cartes'}
        aria-expanded={!hidden}
        aria-controls="home-cards"
        onClick={() => {
          folded.value = !hidden;
        }}
      >
        <Glyph name={hidden ? 'chevronRight' : 'chevronLeft'} size={26} />
      </button>
      <aside id="home-cards" class="home__cards" aria-label="Découverte et profil" hidden={hidden}>
        <DiscoverCard />
        <ProfileCard />
      </aside>
    </>
  );
}
