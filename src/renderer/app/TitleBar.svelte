<script lang="ts">
  import logo from '../assets/brand/logo.webp';
  import { system } from '../state/config';
  import { navigate } from '../state/navigation';
  import { PixelIcon } from '../ui';
  import AccountChip from './AccountChip.svelte';
  import WindowButtons from './WindowButtons.svelte';

  const version = $derived(system.value?.appVersion);
</script>

<header class="titlebar">
  <div class="titlebar__brand">
    <button type="button" aria-label="Accueil" onclick={() => navigate('home')}>
      <img src={logo} alt="" height="36" />
    </button>
    {#if version}<span class="titlebar__version">Launcher {version}</span>{/if}
  </div>
  <div class="titlebar__actions">
    <button type="button" class="titlebar__lumis" onclick={() => navigate('shop')}>
      <PixelIcon name="lumis" size={16} />
      <span>Lumis</span>
    </button>
    <AccountChip />
    <span class="titlebar__divider" aria-hidden="true"></span>
    <div class="titlebar__window">
      <WindowButtons class="titlebar__window-button" />
    </div>
  </div>
</header>
