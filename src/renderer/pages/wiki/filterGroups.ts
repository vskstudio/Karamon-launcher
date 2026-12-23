import type { WikiGroup } from '../../../ipc/contract';

function searchable(text: string): string {
  return text.normalize('NFD').replaceAll(/\p{M}/gu, '').toLowerCase().trim();
}

export function filterGroups(groups: readonly WikiGroup[], query: string): WikiGroup[] {
  const needle = searchable(query);
  if (!needle) return [...groups];
  return groups
    .map((group) => ({ ...group, pages: group.pages.filter((page) => searchable(page.title).includes(needle)) }))
    .filter((group) => group.pages.length > 0);
}
