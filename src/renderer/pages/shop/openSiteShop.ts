import { api } from '../../state/api';
import { links } from '../../state/links';

export function openSiteShop(): void {
  void api.openExternal(links.shop);
}
