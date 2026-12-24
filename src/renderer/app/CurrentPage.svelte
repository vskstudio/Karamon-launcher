<script lang="ts">
  import AccountPage from '../pages/account/AccountPage.svelte';
  import CapturesPage from '../pages/captures/CapturesPage.svelte';
  import HomePage from '../pages/home/HomePage.svelte';
  import PackPage from '../pages/pack/PackPage.svelte';
  import SettingsPage from '../pages/settings/SettingsPage.svelte';
  import ShopPage from '../pages/shop/ShopPage.svelte';
  import SkinsPage from '../pages/skins/SkinsPage.svelte';
  import ToolsPage from '../pages/tools/ToolsPage.svelte';
  import WikiPage from '../pages/wiki/WikiPage.svelte';
  import { location } from '../state/navigation';

  const current = $derived(location.value);
</script>

{#if current.page === 'home'}
  <HomePage />
{:else if current.page === 'wiki'}
  <WikiPage param={current.param} />
{:else if current.page === 'shop'}
  <ShopPage param={current.param} />
{:else if current.page === 'account'}
  <AccountPage />
{:else if current.page === 'skins'}
  <SkinsPage param={current.param} />
{:else if current.page === 'captures'}
  <CapturesPage />
{:else if current.page === 'pack'}
  <PackPage />
{:else if current.page === 'tools'}
  <ToolsPage />
{:else if current.page === 'settings'}
  <SettingsPage param={current.param} />
{/if}
