<script lang="ts">
  import { system } from '../../state/config';
  import { formatGo, MEMORY_STEP_MB, memoryMaxMb, MIN_MEMORY_MB } from '../../state/memory';
  import { editSetting, type SettingsDraft } from '../../state/settings';
  import { cx, Slider } from '../../ui';

  interface SecondMemoryFieldProps {
    draft: SettingsDraft;
  }

  const { draft }: SecondMemoryFieldProps = $props();
  const info = $derived(system.value);
  const both = $derived(draft.memoryMb + draft.secondInstanceMemoryMb);
  const tooMuch = $derived(info !== null && both > info.totalMemMb);
</script>

<div class="settings__block">
  <div class="settings__block-head">
    <span class="settings__block-title">Deuxième jeu lancé</span>
    <span class="settings__block-value num">{formatGo(draft.secondInstanceMemoryMb)}</span>
  </div>
  <div class="settings__slider">
    <Slider
      value={draft.secondInstanceMemoryMb}
      min={MIN_MEMORY_MB}
      max={memoryMaxMb(info?.totalMemMb)}
      step={MEMORY_STEP_MB}
      label="Mémoire du deuxième jeu"
      format={(value) => formatGo(value)}
      onchange={(value) => editSetting('secondInstanceMemoryMb', value)}
    />
  </div>
  <p class={cx('settings__hint', tooMuch && 'settings__hint--warning')}>
    Pour un jeu lancé pendant qu’un autre tourne (autre compte).
    {tooMuch ? `Avec le premier : ${formatGo(both)}, plus que la RAM de ton PC.` : `Les deux ensemble : ${formatGo(both)}.`}
  </p>
</div>
