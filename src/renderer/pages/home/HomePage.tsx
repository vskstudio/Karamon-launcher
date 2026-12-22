import { useEffect } from 'preact/hooks';
import christmas from '../../assets/art/accueil-noel.webp';
import karaball from '../../assets/art/accueil.webp';
import { loadPackInfo } from '../../state/content';
import { Page } from '../../ui';
import { HomeCards } from './HomeCards';
import { HomeHeader } from './HomeHeader';
import { PlayBlock } from './PlayBlock';
import { isChristmas } from './playState';
import './home.css';

export function HomePage() {
  useEffect(() => {
    void loadPackInfo();
  }, []);

  return (
    <Page label="Accueil" scroll={false} padded={false} class="home">
      <img class="home__art" src={isChristmas(new Date()) ? christmas : karaball} alt="" />
      <div class="home__veil" aria-hidden="true" />
      <HomeHeader />
      <HomeCards />
      <PlayBlock />
    </Page>
  );
}
