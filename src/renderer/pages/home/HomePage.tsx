import { useEffect } from 'preact/hooks';
import { loadPackInfo } from '../../state/content';
import { Page } from '../../ui';
import { HomeArt } from './HomeArt';
import { HomeCards } from './HomeCards';
import { HomeHeader } from './HomeHeader';
import { PlayBlock } from './PlayBlock';
import './home.css';

export function HomePage() {
  useEffect(() => {
    void loadPackInfo();
  }, []);

  return (
    <Page label="Accueil" scroll={false} padded={false} class="home">
      <HomeArt />
      <div class="home__veil" aria-hidden="true" />
      <HomeHeader />
      <HomeCards />
      <PlayBlock />
    </Page>
  );
}
