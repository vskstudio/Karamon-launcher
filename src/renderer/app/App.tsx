import { AccountsDialog } from '../features/accounts/AccountsDialog';
import { ReportConsentDialog } from '../features/reports/ReportConsentDialog';
import { location } from '../state/navigation';
import { cx, ToastHost } from '../ui';
import { ConsoleDrawer } from './ConsoleDrawer';
import { Konami } from './Konami';
import { NoticeStack } from './NoticeStack';
import { routeOf } from './routes';
import { Sidebar } from './Sidebar';
import { TitleBar } from './TitleBar';
import './App.css';

export function App() {
  const { page, param } = location.value;
  const Current = routeOf(page).component;
  const home = page === 'home';
  return (
    <div class={cx('shell', home && 'shell--home')}>
      {home ? null : <TitleBar />}
      <div class="shell__body">
        {home ? null : <Sidebar />}
        <main class="shell__main">
          <NoticeStack />
          <Current key={page} param={param} />
          <ConsoleDrawer />
        </main>
      </div>
      <AccountsDialog />
      <ReportConsentDialog />
      <ToastHost />
      <Konami />
    </div>
  );
}
