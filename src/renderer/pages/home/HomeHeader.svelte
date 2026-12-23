<script lang="ts">
  import WindowButtons from '../../app/WindowButtons.svelte';
  import logo from '../../assets/brand/logo.webp';
  import { api } from '../../state/api';
  import { links } from '../../state/links';
  import { navigate } from '../../state/navigation';
  import { isBusy, repairInstall } from '../../state/tasks';
  import { ConfirmDialog, Glyph, IconButton } from '../../ui';

  let confirming = $state(false);

  function repair(): void {
    confirming = false;
    void repairInstall();
  }
</script>

<header class="home-header">
  <img class="home-header__logo" src={logo} alt="Karamon" />
  <IconButton glyph="globe" label="Site" onclick={() => void api.openExternal(links.site)} class="home-header__icon" />
  <IconButton glyph="discord" label="Discord" onclick={() => void api.openExternal(links.discord)} class="home-header__icon" />
  <IconButton glyph="book" label="Wiki" onclick={() => navigate('wiki')} class="home-header__icon" />
  <span class="home-header__spacer"></span>
  <button type="button" class="home-header__action" onclick={() => navigate('shop')}>
    <Glyph name="bag" size={18} strokeWidth={1.75} />
    Boutique
  </button>
  <button type="button" class="home-header__action" disabled={isBusy.value} onclick={() => (confirming = true)}>
    <Glyph name="wrench" size={18} strokeWidth={1.75} />
    Réparer
  </button>
  <IconButton glyph="gear" label="Réglages" onclick={() => navigate('settings')} class="home-header__icon" />
  <WindowButtons class="home-header__icon" />
  <ConfirmDialog
    open={confirming}
    title="Réparer l’installation ?"
    description="Le launcher vérifie les fichiers du jeu et du pack, puis télécharge à nouveau ceux qui manquent ou sont abîmés."
    confirmLabel="Réparer"
    onconfirm={repair}
    onclose={() => (confirming = false)}
  />
</header>
