export const glyphs = {
  close: 'M6 6l12 12M18 6 6 18',
  minimize: 'M5 12h14',
  maximize: 'M5 5h14v14H5Z',
  chevronDown: 'M6 9l6 6 6-6',
  chevronRight: 'M9 6l6 6-6 6',
  chevronLeft: 'M15 6l-6 6 6 6',
  play: 'M7 4.5v15l13-7.5Z',
  search: 'M4 11a7 7 0 1 0 14 0a7 7 0 1 0-14 0ZM20 20l-3.5-3.5',
  plus: 'M12 5v14M5 12h14',
  check: 'M5 12l5 5 9-10',
  rotateLeft: 'M3 12a9 9 0 1 0 3-6.7L3 8M3 3v5h5',
  rotateRight: 'M21 12a9 9 0 1 1-3-6.7L21 8M21 3v5h-5',
  folder: 'M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z',
  terminal: 'M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2ZM7 9l3 3-3 3M13 15h4',
  copy: 'M11 9h7a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2h-7a2 2 0 0 1-2-2v-7a2 2 0 0 1 2-2ZM5 15V5a2 2 0 0 1 2-2h8',
  trash: 'M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3',
  external: 'M14 4h6v6M20 4 10 14M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5',
  warning: 'M12 3 2 21h20ZM12 10v4M12 17.5v.5',
  refresh: 'M20 12a8 8 0 1 1-2.3-5.7L20 8M20 3v5h-5',
  download: 'M12 4v11M7 10l5 5 5-5M5 20h14',
  logout: 'M15 4h4v16h-4M10 8l-4 4 4 4M6 12h10',
  upload: 'M12 20V9M7 14l5-5 5 5M5 4h14',
  user: 'M8 8a4 4 0 1 0 8 0a4 4 0 1 0-8 0ZM4 21a8 8 0 0 1 16 0',
  globe: 'M3 12a9 9 0 1 0 18 0a9 9 0 1 0-18 0ZM8 12a4 9 0 1 0 8 0a4 9 0 1 0-8 0ZM3 12h18',
  discord: 'M3 6Q5 4 9 4l1 2h4l1-2q4 0 6 2l2 11-5 3-2-3q-4 1-8 0l-2 3-5-3ZM8 10a1.8 2.2 0 1 0 .1 0m8 0a1.8 2.2 0 1 0 .1 0',
  book: 'M12 6Q7 3 2 5v14q5-2 10 1 5-3 10-1V5q-5-2-10 1v14',
  bag: 'M4 8h16l1 13H3ZM8 10V7a4 4 0 0 1 8 0v3',
  wrench: 'M21 5l-5 5-3-3 5-5a6 6 0 0 0-8 8l-8 8 4 4 8-8a6 6 0 0 0 7-9Z',
  gear: 'M8.8 12a3.2 3.2 0 1 0 6.4 0a3.2 3.2 0 1 0-6.4 0ZM10.3 3h3.4l.5 2.6 1.8 1 2.5-.8 1.7 2.9-2 1.8v3l2 1.8-1.7 2.9-2.5-.8-1.8 1-.5 2.6h-3.4l-.5-2.6-1.8-1-2.5.8-1.7-2.9 2-1.8v-3l-2-1.8 1.7-2.9 2.5.8 1.8-1Z',
  menu: 'M4 6h16M4 12h16M4 18h16',
  swap: 'M4 8h16l-4-4M20 16H4l4 4',
} as const satisfies Record<string, string>;

export type GlyphName = keyof typeof glyphs;

const solidGlyphs: ReadonlySet<GlyphName> = new Set<GlyphName>(['play', 'discord']);

export function isSolidGlyph(name: GlyphName): boolean {
  return solidGlyphs.has(name);
}
