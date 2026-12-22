import { useState } from 'preact/hooks';
import { WindowButtons } from '../../app/WindowButtons';
import logo from '../../assets/brand/logo.webp';
import { api } from '../../state/api';
import { links } from '../../state/links';
import { navigate } from '../../state/navigation';
import { isBusy, repairInstall } from '../../state/tasks';
import { Glyph, IconButton } from '../../ui';
import { ConfirmDialog } from '../../ui/components/ConfirmDialog';

export function HomeHeader() {
  const [confirming, setConfirming] = useState(false);
  return (
    <header class="home-header">
      <img class="home-header__logo" src={logo} alt="Karamon" />
      <IconButton glyph="globe" label="Site" onClick={() => void api.openExternal(links.site)} class="home-header__icon" />
      <IconButton glyph="discord" label="Discord" onClick={() => void api.openExternal(links.discord)} class="home-header__icon" />
      <IconButton glyph="book" label="Wiki" onClick={() => navigate('wiki')} class="home-header__icon" />
      <span class="home-header__spacer" />
      <button type="button" class="home-header__action" onClick={() => navigate('shop')}>
        <Glyph name="bag" size={18} strokeWidth={1.75} />
        Boutique
      </button>
      <button type="button" class="home-header__action" disabled={isBusy.value} onClick={() => setConfirming(true)}>
        <Glyph name="wrench" size={18} strokeWidth={1.75} />
        Réparer
      </button>
      <IconButton glyph="gear" label="Réglages" onClick={() => navigate('settings')} class="home-header__icon" />
      <WindowButtons class="home-header__icon" />
      <ConfirmDialog
        open={confirming}
        title="Réparer l’installation ?"
        description="Le launcher vérifie les fichiers du jeu et du pack, puis télécharge à nouveau ceux qui manquent ou sont abîmés."
        confirmLabel="Réparer"
        onConfirm={() => {
          setConfirming(false);
          void repairInstall();
        }}
        onClose={() => setConfirming(false)}
      />
    </header>
  );
}
