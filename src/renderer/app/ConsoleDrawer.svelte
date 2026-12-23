<script lang="ts">
  import { api } from '../state/api';
  import { clearLog, consoleOpen, logLines, logText } from '../state/console';
  import { Button, cx, IconButton, toast } from '../ui';

  const FOLLOW_THRESHOLD = 24;

  let list = $state<HTMLElement | null>(null);
  let following = true;
  const lines = $derived(logLines.value);

  $effect(() => {
    if (!consoleOpen.value) following = true;
  });

  $effect(() => {
    if (list && lines.length > 0 && following) list.scrollTop = list.scrollHeight;
  });

  function followWhenAtEnd({ currentTarget }: { currentTarget: HTMLElement }): void {
    const distanceToEnd = currentTarget.scrollHeight - currentTarget.scrollTop - currentTarget.clientHeight;
    following = distanceToEnd < FOLLOW_THRESHOLD;
  }

  async function exportLogs(): Promise<void> {
    try {
      if (await api.exportLogs(logText())) toast('Journaux exportés.');
    } catch (error) {
      toast(error instanceof Error ? error.message : String(error), 'error');
    }
  }

  async function copyLogs(): Promise<void> {
    try {
      await navigator.clipboard.writeText(logText());
      toast('Journaux copiés.');
    } catch {
      toast('Copie impossible.', 'error');
    }
  }
</script>

{#if consoleOpen.value}
  <section class="console" aria-label="Console">
    <header class="console__head">
      <span class="console__title">Console</span>
      <span class="console__spacer"></span>
      <Button size="sm" glyph="copy" onclick={() => void copyLogs()}>Copier</Button>
      <Button size="sm" glyph="download" onclick={() => void exportLogs()}>Exporter</Button>
      <Button size="sm" glyph="trash" onclick={clearLog}>Effacer</Button>
      <IconButton glyph="close" label="Fermer la console" size="sm" onclick={() => (consoleOpen.value = false)} />
    </header>
    <div bind:this={list} class="console__lines selectable" role="log" aria-live="off" onscroll={followWhenAtEnd}>
      {#each lines as line (line.id)}
        <div class={cx('console__line', `console__line--${line.tone}`)}><span class="console__time">{line.time}</span>{line.text}</div>
      {/each}
    </div>
  </section>
{/if}
