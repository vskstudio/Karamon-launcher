<script lang="ts">
  import './Spinner.css';

  interface SpinnerProps {
    size?: number;
    label?: string;
  }

  const { size = 20, label }: SpinnerProps = $props();
</script>

<span
  class="ui-spinner"
  style:width="{size}px"
  style:height="{size}px"
  role={label ? 'status' : undefined}
  aria-label={label}
  aria-hidden={label ? undefined : 'true'}
></span>
