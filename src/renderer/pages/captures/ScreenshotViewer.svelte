<script lang="ts">
  import type { ScreenshotEntry } from '../../../ipc/contract';
  import { Button, IconButton } from '../../ui';
  import { isTopLayer, openModalLayer } from '../../ui/overlayStack';
  import { formatDayTime, formatSize } from '../../util/format';

  interface ScreenshotViewerProps {
    entries: readonly ScreenshotEntry[];
    index: number | null;
    onindexchange: (index: number) => void;
    onclose: () => void;
    oncopy: (entry: ScreenshotEntry) => void;
    ondelete: (entry: ScreenshotEntry) => void;
  }

  interface Loaded {
    url: string;
    resolution: string;
  }

  const { entries, index, onindexchange, onclose, oncopy, ondelete }: ScreenshotViewerProps = $props();
  const titleId = $props.id();
  const token = Symbol('screenshot-viewer');
  let loaded = $state.raw<Loaded | null>(null);
  const entry = $derived(index === null ? undefined : entries[index]);

  function showAboveEverything(scrim: HTMLElement): () => void {
    return openModalLayer(scrim, () => onclose(), token);
  }

  function closeFromScrim(event: MouseEvent): void {
    if (event.target === event.currentTarget) onclose();
  }

  function moveWithArrows(event: KeyboardEvent): void {
    if (index === null || !isTopLayer(token)) return;
    const target = event.key === 'ArrowLeft' ? index - 1 : event.key === 'ArrowRight' ? index + 1 : index;
    if (target === index || !entries[target]) return;
    event.preventDefault();
    onindexchange(target);
  }

  function readResolution(image: HTMLImageElement, url: string): void {
    if (image.naturalWidth > 0) loaded = { url, resolution: `${image.naturalWidth} × ${image.naturalHeight}` };
  }
</script>

<svelte:document onkeydown={moveWithArrows} />

{#if entry && index !== null}
  <div class="shot-viewer" role="presentation" onmousedown={closeFromScrim} {@attach showAboveEverything}>
    <div class="shot-viewer__frame" role="dialog" aria-modal="true" aria-labelledby={titleId} tabindex="-1">
      <header class="shot-viewer__head">
        <div class="shot-viewer__caption">
          <h2 id={titleId} class="shot-viewer__title num">{formatDayTime(entry.mtime)}</h2>
          <p class="shot-viewer__meta">
            <span class="mono">{entry.name}</span>
            <span class="num">{formatSize(entry.size)}</span>
            {#if loaded?.url === entry.url}<span class="num">{loaded.resolution}</span>{/if}
            <span class="num">{index + 1} sur {entries.length}</span>
          </p>
        </div>
        <div class="shot-viewer__actions">
          <Button size="sm" glyph="copy" onclick={() => oncopy(entry)}>Copier</Button>
          <Button size="sm" glyph="trash" variant="danger" onclick={() => ondelete(entry)}>Supprimer</Button>
          <IconButton glyph="close" label="Fermer" size="sm" onclick={onclose} />
        </div>
      </header>
      <div class="shot-viewer__stage">
        <img
          class="shot-viewer__image"
          src={entry.url}
          alt="Capture du {formatDayTime(entry.mtime)}"
          draggable="false"
          onload={(event) => readResolution(event.currentTarget as HTMLImageElement, entry.url)}
        />
        {#if index > 0}
          <IconButton
            glyph="chevronLeft"
            label="Capture précédente"
            class="shot-viewer__nav shot-viewer__nav--prev"
            onclick={() => onindexchange(index - 1)}
          />
        {/if}
        {#if index < entries.length - 1}
          <IconButton
            glyph="chevronRight"
            label="Capture suivante"
            class="shot-viewer__nav shot-viewer__nav--next"
            onclick={() => onindexchange(index + 1)}
          />
        {/if}
      </div>
    </div>
  </div>
{/if}
