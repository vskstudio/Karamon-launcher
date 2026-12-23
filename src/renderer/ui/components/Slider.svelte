<script lang="ts">
  import './Controls.css';

  interface SliderProps {
    value: number;
    min: number;
    max: number;
    step?: number;
    onchange: (value: number) => void;
    label: string;
    format?: (value: number) => string;
    marks?: readonly number[];
    disabled?: boolean;
  }

  const { value, min, max, step = 1, onchange, label, format = String, marks = [], disabled = false }: SliderProps = $props();
  let track: HTMLElement;

  const percentOf = (amount: number): number => (max > min ? ((clamp(amount) - min) / (max - min)) * 100 : 0);

  function clamp(amount: number): number {
    return Math.min(max, Math.max(min, amount));
  }

  function commit(next: number): void {
    const snapped = clamp(Math.round((next - min) / step) * step + min);
    if (snapped !== value) onchange(snapped);
  }

  function valueAt(clientX: number): number {
    const { left, width } = track.getBoundingClientRect();
    return width === 0 ? value : min + ((clientX - left) / width) * (max - min);
  }

  function grab(event: PointerEvent & { currentTarget: HTMLElement }): void {
    if (disabled) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    event.currentTarget.focus();
    commit(valueAt(event.clientX));
  }

  function drag(event: PointerEvent & { currentTarget: HTMLElement }): void {
    if (event.currentTarget.hasPointerCapture(event.pointerId)) commit(valueAt(event.clientX));
  }

  function moveWithKeys(event: KeyboardEvent): void {
    const page = Math.max(step, (max - min) / 10);
    const moves: Record<string, number> = {
      ArrowRight: value + step,
      ArrowUp: value + step,
      ArrowLeft: value - step,
      ArrowDown: value - step,
      PageUp: value + page,
      PageDown: value - page,
      Home: min,
      End: max,
    };
    const next = moves[event.key];
    if (next === undefined) return;
    event.preventDefault();
    commit(next);
  }
</script>

<div
  class="ui-slider"
  role="slider"
  tabindex={disabled ? -1 : 0}
  aria-label={label}
  aria-valuemin={min}
  aria-valuemax={max}
  aria-valuenow={value}
  aria-valuetext={format(value)}
  aria-disabled={disabled || undefined}
  onpointerdown={grab}
  onpointermove={drag}
  onkeydown={moveWithKeys}
>
  <div bind:this={track} class="ui-slider__track">
    <div class="ui-slider__fill" style:width="{percentOf(value)}%"></div>
    {#each marks as mark (mark)}
      <span class="ui-slider__mark" style:left="{percentOf(mark)}%" aria-hidden="true"></span>
    {/each}
    <span class="ui-slider__thumb" style:left="{percentOf(value)}%" aria-hidden="true"></span>
  </div>
</div>
