<script lang="ts">
  import { editSetting } from '../../state/settings';
  import { Segmented, TextField, type SegmentedItem } from '../../ui';
  import { jvmPresets, presetForArgs, type JvmPresetId } from './jvmPresets';

  interface JvmFieldProps {
    args: string;
  }

  type PresetChoice = JvmPresetId | 'custom';

  const { args }: JvmFieldProps = $props();

  const items: readonly SegmentedItem<PresetChoice>[] = [
    ...jvmPresets.map((item) => ({ value: item.id, label: item.label })),
    { value: 'custom', label: 'Personnalisé' },
  ];

  let argsInput = $state<HTMLInputElement | null>(null);
  const preset = $derived(presetForArgs(args));
  const unnamedHint = $derived(args.trim() ? 'Arguments écrits à la main.' : 'Aucun argument ajouté, Java garde ses réglages par défaut.');

  function choose(choice: PresetChoice): void {
    const chosen = jvmPresets.find((item) => item.id === choice);
    if (chosen) editSetting('jvmArgs', chosen.args);
    else argsInput?.focus();
  }
</script>

<div class="settings__block">
  <div class="settings__block-head"><span class="settings__block-title">Préréglage JVM</span></div>
  <p class="settings__hint">{preset?.description ?? unnamedHint} Garde le préréglage recommandé sauf si tu sais ce que tu changes.</p>
  <div class="settings__presets">
    <Segmented {items} value={preset?.id ?? 'custom'} onchange={choose} label="Préréglage JVM" size="sm" />
  </div>
  <TextField
    label="Arguments JVM avancés"
    value={args}
    oninput={(value) => editSetting('jvmArgs', value)}
    placeholder="-XX:+UseG1GC -XX:MaxGCPauseMillis=50"
    mono
    bind:element={argsInput}
  />
</div>
