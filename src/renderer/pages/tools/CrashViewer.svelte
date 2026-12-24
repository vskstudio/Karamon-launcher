<script lang="ts">
  import type { CrashReport } from '../../../ipc/contract';
  import { api } from '../../state/api';
  import { Button, Dialog, Spinner } from '../../ui';
  import { formatDayTime } from '../../util/format';
  import { copyCrash, revealCrash } from './crashActions';

  interface CrashViewerProps {
    report: CrashReport | null;
    onclose: () => void;
  }

  type CrashContent = { status: 'loading' } | { status: 'ready'; text: string } | { status: 'error' };

  const { report, onclose }: CrashViewerProps = $props();
  let content = $state.raw<CrashContent>({ status: 'loading' });
  const name = $derived(report?.name);
  const text = $derived(content.status === 'ready' ? content.text : (report?.excerpt ?? ''));

  $effect(() => {
    if (name === undefined) return;
    let left = false;
    const settle = (next: CrashContent) => {
      if (!left) content = next;
    };
    content = { status: 'loading' };
    void api.readCrash(name).then(
      (full) => settle({ status: 'ready', text: full }),
      () => settle({ status: 'error' }),
    );
    return () => {
      left = true;
    };
  });
</script>

<Dialog
  open={report !== null}
  {onclose}
  size="lg"
  title={report?.summary ?? ''}
  description={report ? `${report.name}, ${formatDayTime(report.mtime)}` : ''}
>
  {#if content.status === 'loading'}
    <div class="tools__crash-loading">
      <Spinner size={14} />
      <span>Chargement du rapport complet…</span>
    </div>
  {:else if content.status === 'error'}
    <p class="tools__crash-error">Rapport complet illisible, voici l’extrait.</p>
  {/if}
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <pre class="tools__crash-text mono selectable" tabindex="0" aria-label="Contenu du rapport">{text}</pre>
  {#snippet footer()}
    {#if report}
      <Button glyph="copy" onclick={() => void copyCrash(report)}>Copier</Button>
      <Button glyph="folder" onclick={() => void revealCrash(report)}>Afficher le fichier</Button>
      <Button variant="primary" onclick={onclose}>Fermer</Button>
    {/if}
  {/snippet}
</Dialog>
