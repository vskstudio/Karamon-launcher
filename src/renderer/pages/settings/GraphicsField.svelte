<script lang="ts">
  import { GRAPHICS_PRESET_LABELS, GRAPHICS_PRESETS, type GraphicsPreset } from '../../../shared/GraphicsPreset';
  import { system } from '../../state/config';
  import { potatoMemoryNote } from '../../state/memory';
  import { editSetting } from '../../state/settings';
  import { Segmented } from '../../ui';

  interface GraphicsFieldProps {
    preset: GraphicsPreset;
  }

  const { preset }: GraphicsFieldProps = $props();

  const items = GRAPHICS_PRESETS.map((value) => ({ value, label: GRAPHICS_PRESET_LABELS[value] }));

  const descriptions: Readonly<Record<GraphicsPreset, string>> = {
    light: 'Pour les petites configs : le jeu le plus fluide possible, au prix du décor.',
    balanced: 'Le compromis : plus fluide que Beau, sans trop sacrifier le décor.',
    full: 'Tes réglages tels quels : shaders, vue lointaine et effets si ton PC suit.',
  };

  const info = $derived(system.value);
</script>

<div class="settings__block">
  <p class="settings__hint">{descriptions[preset]}</p>
  <div class="settings__presets">
    <Segmented {items} value={preset} onchange={(value) => editSetting('graphicsPreset', value)} label="Qualité graphique" size="sm" />
  </div>
  <div class="settings__details">
    {#if info && info.lowEndReasons.length > 0}
      <p class="settings__reasons">Léger est conseillé parce que ton PC a : {info.lowEndReasons.join(', ')}.</p>
    {/if}
    <ul class="settings__list">
      {#if preset === 'light'}
        <li>Shaders coupés à chaque lancement. Tu peux les rallumer en jeu, ton shader reste sélectionné.</li>
        <li>
          Graphismes au minimum : distance de rendu 6 et simulation 5 (comme le serveur), mode rapide, sans nuages, ombres ni flou des
          menus, particules minimales, feuilles et météo rapides.
        </li>
        <li>
          Mods visuels lourds désactivés : Voxy (vue lointaine), Particle Rain et Sound Physics. Ils ne servent qu’à l’affichage et au son,
          le serveur ne les demande pas. Particular reste actif, parce que le serveur le demande.
        </li>
        {#if info}<li>{potatoMemoryNote(info)}</li>{/if}
      {:else if preset === 'balanced'}
        <li>Shaders coupés à chaque lancement. Tu peux les rallumer en jeu, ton shader reste sélectionné.</li>
        <li>Distance de rendu 8 et simulation 5, nuages rapides, particules réduites.</li>
        <li>
          Dans Sodium : entités et faces cachées non dessinées, occlusion par le brouillard, textures animées seulement si visibles. Le
          reste de tes réglages est gardé.
        </li>
        <li>Voxy (vue lointaine) désactivé. Les autres mods visuels restent actifs.</li>
      {:else}
        <li>Le launcher ne touche à rien : tes réglages et tous les mods restent comme tu les as laissés.</li>
      {/if}
      {#if preset !== 'full'}
        <li>Un réglage déjà plus bas n’est jamais remonté. Repasse sur Beau pour tout retrouver comme avant.</li>
      {/if}
    </ul>
  </div>
</div>
