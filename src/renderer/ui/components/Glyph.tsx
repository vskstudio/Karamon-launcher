import type { JSX } from 'preact';

const paths = {
  close: <path d="M6 6l12 12M18 6 6 18" />,
  minimize: <path d="M5 12h14" />,
  maximize: <rect x="5" y="5" width="14" height="14" />,
  chevronDown: <path d="m6 9 6 6 6-6" />,
  chevronRight: <path d="m9 6 6 6-6 6" />,
  chevronLeft: <path d="m15 6-6 6 6 6" />,
  play: <path d="M7 4.5v15l13-7.5Z" fill="currentColor" stroke="none" />,
  search: (
    <>
      <circle cx="11" cy="11" r="7" />
      <path d="m20 20-3.5-3.5" />
    </>
  ),
  plus: <path d="M12 5v14M5 12h14" />,
  check: <path d="m5 12 5 5 9-10" />,
  rotateLeft: (
    <>
      <path d="M3 12a9 9 0 1 0 3-6.7L3 8" />
      <path d="M3 3v5h5" />
    </>
  ),
  rotateRight: (
    <>
      <path d="M21 12a9 9 0 1 1-3-6.7L21 8" />
      <path d="M21 3v5h-5" />
    </>
  ),
  folder: <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z" />,
  terminal: (
    <>
      <rect x="3" y="4" width="18" height="16" rx="2" />
      <path d="m7 9 3 3-3 3M13 15h4" />
    </>
  ),
  copy: (
    <>
      <rect x="9" y="9" width="11" height="11" rx="2" />
      <path d="M5 15V5a2 2 0 0 1 2-2h8" />
    </>
  ),
  trash: <path d="M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3" />,
  external: (
    <>
      <path d="M14 4h6v6M20 4 10 14" />
      <path d="M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5" />
    </>
  ),
  warning: (
    <>
      <path d="M12 3 2 21h20Z" />
      <path d="M12 10v4M12 17.5v.5" />
    </>
  ),
  refresh: (
    <>
      <path d="M20 12a8 8 0 1 1-2.3-5.7L20 8" />
      <path d="M20 3v5h-5" />
    </>
  ),
  download: <path d="M12 4v11M7 10l5 5 5-5M5 20h14" />,
  logout: <path d="M15 4h4v16h-4M10 8l-4 4 4 4M6 12h10" />,
  upload: <path d="M12 20V9M7 14l5-5 5 5M5 4h14" />,
  user: (
    <>
      <circle cx="12" cy="8" r="4" />
      <path d="M4 21a8 8 0 0 1 16 0" />
    </>
  ),
  globe: (
    <>
      <circle cx="12" cy="12" r="9" />
      <ellipse cx="12" cy="12" rx="4" ry="9" />
      <path d="M3 12h18" />
    </>
  ),
  discord: (
    <path
      d="M3 6Q5 4 9 4l1 2h4l1-2q4 0 6 2l2 11-5 3-2-3q-4 1-8 0l-2 3-5-3ZM8 10a1.8 2.2 0 1 0 .1 0m8 0a1.8 2.2 0 1 0 .1 0"
      fill="currentColor"
      fill-rule="evenodd"
      stroke="none"
    />
  ),
  book: <path d="M12 6Q7 3 2 5v14q5-2 10 1 5-3 10-1V5q-5-2-10 1v14" />,
  bag: <path d="M4 8h16l1 13H3ZM8 10V7a4 4 0 0 1 8 0v3" />,
  wrench: <path d="M21 5l-5 5-3-3 5-5a6 6 0 0 0-8 8l-8 8 4 4 8-8a6 6 0 0 0 7-9Z" />,
  gear: (
    <>
      <circle cx="12" cy="12" r="3.2" />
      <path d="M10.3 3h3.4l.5 2.6 1.8 1 2.5-.8 1.7 2.9-2 1.8v3l2 1.8-1.7 2.9-2.5-.8-1.8 1-.5 2.6h-3.4l-.5-2.6-1.8-1-2.5.8-1.7-2.9 2-1.8v-3l-2-1.8 1.7-2.9 2.5.8 1.8-1Z" />
    </>
  ),
  menu: <path d="M4 6h16M4 12h16M4 18h16" />,
  swap: <path d="M4 8h16l-4-4M20 16H4l4 4" />,
  stop: <rect x="6" y="6" width="12" height="12" fill="currentColor" stroke="none" />,
} satisfies Record<string, JSX.Element>;

export type GlyphName = keyof typeof paths;

interface GlyphProps {
  name: GlyphName;
  size?: number;
  strokeWidth?: number;
  class?: string;
}

export function Glyph({ name, size = 16, strokeWidth = 2, class: className }: GlyphProps) {
  return (
    <svg
      class={className}
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width={strokeWidth}
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
      focusable="false"
    >
      {paths[name]}
    </svg>
  );
}
