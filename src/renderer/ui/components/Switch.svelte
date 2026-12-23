<script lang="ts">
  import { cx } from '../cx';
  import './Controls.css';

  interface SwitchProps {
    checked: boolean;
    onchange: (checked: boolean) => void;
    label: string;
    describedBy?: string;
    disabled?: boolean;
  }

  const { checked, onchange, label, describedBy, disabled = false }: SwitchProps = $props();
</script>

<button
  type="button"
  role="switch"
  class={cx('ui-switch', checked && 'is-on')}
  aria-checked={checked}
  aria-label={label}
  aria-describedby={describedBy}
  {disabled}
  onclick={() => onchange(!checked)}
>
  <span class="ui-switch__thumb"></span>
</button>
