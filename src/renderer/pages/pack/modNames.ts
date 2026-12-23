export function modDisplayName(fileName: string): string {
  const base = fileName.replace(/\.jar(\.disabled)?$/i, '');
  const withoutVersion = base.split(/[-_+](?=v?\d)/)[0] ?? base;
  const words = withoutVersion.replaceAll(/[-_]+/g, ' ').trim();
  if (!words) return base;
  return words.replaceAll(/\b\p{L}/gu, (letter) => letter.toUpperCase());
}
