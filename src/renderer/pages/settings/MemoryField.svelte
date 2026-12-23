<script lang="ts">
  import { system } from '../../state/config';
  import {
    formatGo,
    MEMORY_STEP_MB,
    memoryMaxMb,
    memoryVerdict,
    MIN_COMFORTABLE_MEMORY_MB,
    MIN_MEMORY_MB,
    RECOMMENDED_MAX_MB,
  } from '../../state/memory';
  import { editSetting, type SettingsDraft } from '../../state/settings';
  import { cx, Slider, Tag } from '../../ui';

  interface MemoryFieldProps {
    draft: SettingsDraft;
  }

  const { draft }: MemoryFieldProps = $props();
  const info = $derived(system.value);
  const max = $derived(memoryMaxMb(info?.totalMemMb));
  const verdict = $derived(memoryVerdict(draft.memoryMb, info, draft.graphicsPreset === 'light'));
</script>

<div class="settings__block">
  <div class="settings__block-head">
    <span class="settings__block-title">Mémoire allouée</span>
    <Tag tone={verdict.tone}>{verdict.label}</Tag>
  </div>
  <div class="settings__memory">
    <span class="settings__memory-value num">{formatGo(draft.memoryMb)}</span>
    {#if info}<span class="settings__memory-total num">sur {formatGo(info.totalMemMb, 0)} de RAM</span>{/if}
  </div>
  <div class="settings__slider">
    <Slider
      value={draft.memoryMb}
      min={MIN_MEMORY_MB}
      {max}
      step={MEMORY_STEP_MB}
      label="Mémoire allouée"
      format={(value) => formatGo(value)}
      marks={[MIN_COMFORTABLE_MEMORY_MB, RECOMMENDED_MAX_MB]}
      onchange={(value) => editSetting('memoryMb', value)}
    />
  </div>
  <div class="settings__scale num" aria-hidden="true">
    <span>{formatGo(MIN_MEMORY_MB)}</span>
    <span>{MIN_COMFORTABLE_MEMORY_MB / 1024} à {formatGo(RECOMMENDED_MAX_MB)} recommandés</span>
    <span>{formatGo(max, 0)}</span>
  </div>
  {#if verdict.hint}
    <p class={cx('settings__hint', verdict.tone !== 'success' && 'settings__hint--warning')}>{verdict.hint}</p>
  {/if}
</div>
