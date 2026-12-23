import type { ComponentType } from 'preact';
import { AccountPage } from '../pages/account/AccountPage';
import { CapturesPage } from '../pages/captures/CapturesPage';
import { HomePage } from '../pages/home/HomePage';
import { PackPage } from '../pages/pack/PackPage';
import { SettingsPage } from '../pages/settings/SettingsPage';
import { ShopPage } from '../pages/shop/ShopPage';
import { SkinsPage } from '../pages/skins/SkinsPage';
import { ToolsPage } from '../pages/tools/ToolsPage';
import { WikiPage } from '../pages/wiki/WikiPage';
import type { PageId } from '../state/navigation';

export type RoutedPage = ComponentType<{ param: string | null }>;

export const pages: Readonly<Record<PageId, RoutedPage>> = {
  home: HomePage,
  wiki: WikiPage,
  shop: ShopPage,
  account: AccountPage,
  skins: SkinsPage,
  captures: CapturesPage,
  pack: PackPage,
  tools: ToolsPage,
  settings: SettingsPage,
};
