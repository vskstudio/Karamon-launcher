<script lang="ts">
  import { api } from '../state/api';
  import { IconButton } from '../ui';

  interface WindowButtonsProps {
    class: string;
  }

  const { class: className }: WindowButtonsProps = $props();
</script>

<IconButton glyph="minimize" label="Réduire" onclick={() => api.minimize()} class={className} />
<IconButton glyph="maximize" label="Agrandir" onclick={() => api.maximize()} class={className} />
<IconButton glyph="close" label="Fermer" tone="danger" onclick={() => api.close()} class={className} />
