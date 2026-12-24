<script lang="ts">
  import AccountsDialog from '../features/accounts/AccountsDialog.svelte';
  import ReportConsentDialog from '../features/reports/ReportConsentDialog.svelte';
  import { location } from '../state/navigation';
  import { cx, ToastHost } from '../ui';
  import ConsoleDrawer from './ConsoleDrawer.svelte';
  import CurrentPage from './CurrentPage.svelte';
  import Konami from './Konami.svelte';
  import NoticeStack from './NoticeStack.svelte';
  import Sidebar from './Sidebar.svelte';
  import TitleBar from './TitleBar.svelte';
  import './App.css';

  const home = $derived(location.value.page === 'home');
</script>

<div class={cx('shell', home && 'shell--home')}>
  {#if !home}<TitleBar />{/if}
  <div class="shell__body">
    {#if !home}<Sidebar />{/if}
    <main class="shell__main">
      <NoticeStack />
      <CurrentPage />
      <ConsoleDrawer />
    </main>
  </div>
  <AccountsDialog />
  <ReportConsentDialog />
  <ToastHost />
  <Konami />
</div>
