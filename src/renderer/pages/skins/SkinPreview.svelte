<script lang="ts">
  import { IconButton, Spinner } from '../../ui';
  import { drawSkin, SKIN_CANVAS_HEIGHT, SKIN_CANVAS_WIDTH, type SkinModel, type SkinView } from './skinRender';

  interface SkinPreviewProps {
    image: HTMLImageElement | null;
    model: SkinModel;
    loading: boolean;
    emptyText: string;
  }

  const turnOrder: readonly SkinView[] = ['front', 'right', 'back', 'left'];

  const viewLabels: Readonly<Record<SkinView, string>> = {
    front: 'De face',
    right: 'Côté droit',
    back: 'De dos',
    left: 'Côté gauche',
  };

  const { image, model, loading, emptyText }: SkinPreviewProps = $props();
  let view = $state<SkinView>('front');

  function draw(canvas: HTMLCanvasElement): void {
    drawSkin(canvas, image, model, view);
  }

  function turn(step: number): void {
    view = turnOrder[(turnOrder.indexOf(view) + step + turnOrder.length) % turnOrder.length] ?? 'front';
  }
</script>

<div class="skins__stage">
  {#if !image && !loading}<p class="skins__empty">{emptyText}</p>{/if}
  <div class="skins__figure">
    {#if image}
      {#key view}
        <canvas class="skins__canvas" width={SKIN_CANVAS_WIDTH} height={SKIN_CANVAS_HEIGHT} {@attach draw}
          >Aperçu du skin, {viewLabels[view].toLowerCase()}</canvas
        >
      {/key}
    {:else if loading}
      <Spinner size={28} label="Chargement du skin" />
    {/if}
  </div>
  {#if image}
    <div class="skins__controls">
      <IconButton glyph="rotateLeft" label="Tourner à gauche" onclick={() => turn(-1)} />
      <span class="skins__view" aria-live="polite">{viewLabels[view]}</span>
      <IconButton glyph="rotateRight" label="Tourner à droite" onclick={() => turn(1)} />
    </div>
  {/if}
</div>
