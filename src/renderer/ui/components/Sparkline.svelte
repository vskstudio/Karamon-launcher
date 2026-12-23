<script lang="ts">
  interface SparklineProps {
    values: readonly number[];
    label: string;
    width?: number;
    height?: number;
    color?: string;
  }

  const { values, label, width = 300, height = 48, color = 'var(--accent)' }: SparklineProps = $props();
  const gradientId = $props.id();
  const max = $derived(Math.max(1, ...values));
  const step = $derived(width / (values.length - 1));
  const points = $derived(values.map((value, index) => [index * step, height - 3 - (value / max) * (height - 8)] as const));
  const line = $derived(points.map(([x, y]) => `${x.toFixed(1)},${y.toFixed(1)}`).join(' '));
  const last = $derived(points.at(-1) ?? [width, height]);
</script>

{#if values.length < 2}
  <svg viewBox="0 0 {width} {height}" width="100%" {height} role="img" aria-label={label} />
{:else}
  <svg viewBox="0 0 {width} {height}" width="100%" {height} preserveAspectRatio="none" role="img" aria-label={label}>
    <defs>
      <linearGradient id={gradientId} x1="0" y1="0" x2="0" y2="1">
        <stop offset="0" stop-color={color} stop-opacity="0.35" />
        <stop offset="1" stop-color={color} stop-opacity="0" />
      </linearGradient>
    </defs>
    <polygon points="0,{height} {line} {width},{height}" fill="url(#{gradientId})" />
    <polyline
      points={line}
      fill="none"
      stroke={color}
      stroke-width="2"
      stroke-linejoin="round"
      stroke-linecap="round"
      vector-effect="non-scaling-stroke"
    />
    <circle cx={last[0]} cy={last[1]} r="3.5" fill="#fff" stroke={color} stroke-width="2" vector-effect="non-scaling-stroke" />
  </svg>
{/if}
