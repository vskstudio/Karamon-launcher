<script lang="ts">
  import { glyphs, isSolidGlyph, type GlyphName } from '../glyphs';

  interface GlyphProps {
    name: GlyphName;
    size?: number;
    strokeWidth?: number;
    class?: string;
  }

  const { name, size = 16, strokeWidth = 2, class: className }: GlyphProps = $props();
  const solid = $derived(isSolidGlyph(name));
</script>

<svg
  class={className}
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill={solid ? 'currentColor' : 'none'}
  fill-rule="evenodd"
  stroke={solid ? 'none' : 'currentColor'}
  stroke-width={strokeWidth}
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
  focusable="false"
>
  <path d={glyphs[name]} />
</svg>
