<script lang="ts">
  import { cx } from '../cx';
  import type { Tone } from '../tone';
  import './Tag.css';

  interface StatusDotProps {
    tone?: Tone;
    pulse?: boolean;
  }

  const { tone = 'success', pulse = false }: StatusDotProps = $props();
</script>

<span class={cx('ui-dot', `ui-dot--${tone}`, pulse && 'ui-dot--pulse')} aria-hidden="true"></span>
