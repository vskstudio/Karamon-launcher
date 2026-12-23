import type { ScreenshotEntry } from '../../../ipc/contract';
import { dayLabel } from '../../util/format';

export interface DayGroup {
  key: string;
  label: string;
  items: ScreenshotEntry[];
}

export function groupByDay(items: readonly ScreenshotEntry[]): DayGroup[] {
  const groups: DayGroup[] = [];
  for (const item of items) {
    const key = new Date(item.mtime).toDateString();
    const last = groups.at(-1);
    if (last?.key === key) last.items.push(item);
    else groups.push({ key, label: dayLabel(item.mtime), items: [item] });
  }
  return groups;
}
