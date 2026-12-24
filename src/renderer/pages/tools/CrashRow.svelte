<script lang="ts">
  import type { CrashReport } from '../../../ipc/contract';
  import { isOutOfMemory } from '../../state/crashes';
  import { Button, cx, Glyph, IconButton } from '../../ui';
  import { formatShortDate } from '../../util/format';
  import { copyCrash, revealCrash } from './crashActions';

  interface CrashRowProps {
    report: CrashReport;
    onopen: () => void;
    ondelete: () => void;
  }

  const { report, onopen, ondelete }: CrashRowProps = $props();
</script>

<li class="tools__row">
  <span class={cx('tools__row-icon', isOutOfMemory(report) && 'tools__row-icon--warning')} aria-hidden="true">
    <Glyph name="warning" size={16} />
  </span>
  <span class="tools__row-text">
    <span class="tools__row-title">{report.summary}</span>
    <span class="tools__row-sub">
      <span class="num">{formatShortDate(report.mtime)}</span>, <span class="mono">{report.name}</span>
    </span>
  </span>
  <span class="tools__row-actions">
    <Button size="sm" onclick={onopen}>Voir</Button>
    <IconButton glyph="copy" size="sm" label="Copier le rapport" onclick={() => void copyCrash(report)} />
    <IconButton glyph="folder" size="sm" label="Afficher le fichier" onclick={() => void revealCrash(report)} />
    <IconButton glyph="trash" size="sm" tone="danger" label="Supprimer le rapport" onclick={ondelete} />
  </span>
</li>
