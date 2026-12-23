<script lang="ts">
  import { onMount, tick } from 'svelte';
  import type { JavaCandidate } from '../../../ipc/contract';
  import { KARAMON } from '../../../shared/Karamon';
  import { api } from '../../state/api';
  import { editSetting } from '../../state/settings';
  import { IconButton, Select, Spinner, TextField, toast, type SelectItem } from '../../ui';

  interface JavaFieldProps {
    javaPath: string;
  }

  type JavaChoice = 'auto' | 'custom' | `java:${string}`;

  const { javaPath }: JavaFieldProps = $props();
  const descriptionId = $props.id();

  let candidates = $state.raw<JavaCandidate[] | null>(null);
  let customChosen = $state(false);
  let scanning = $state(false);
  let pathInput = $state<HTMLInputElement | null>(null);

  const path = $derived(javaPath.trim());
  const known = $derived(path === '' || candidates === null || candidates.some((candidate) => candidate.path === path));
  const custom = $derived(customChosen || !known);
  const choice = $derived<JavaChoice>(custom ? 'custom' : path === '' ? 'auto' : `java:${path}`);
  const items = $derived<SelectItem<JavaChoice>[]>([
    { value: 'auto', label: 'Automatique (recommandé)' },
    ...(candidates ?? []).map((candidate) => ({
      value: `java:${candidate.path}` as const,
      label: `Java ${candidate.version}, ${candidate.vendor}`,
    })),
    { value: 'custom', label: 'Autre chemin…' },
  ]);

  async function scan(manual: boolean): Promise<void> {
    scanning = true;
    try {
      candidates = await api.listJava();
    } catch {
      candidates = [];
      if (manual) toast('La recherche de Java a échoué.', 'error');
    } finally {
      scanning = false;
    }
  }

  async function chooseCustomPath(): Promise<void> {
    customChosen = true;
    await tick();
    pathInput?.focus();
  }

  function pick(next: JavaChoice): void {
    if (next === 'custom') {
      void chooseCustomPath();
      return;
    }
    customChosen = false;
    editSetting('javaPath', next === 'auto' ? '' : next.slice('java:'.length));
  }

  onMount(() => void scan(false));
</script>

<div class="settings__block">
  <div class="settings__block-head"><span class="settings__block-title">Java</span></div>
  <p id={descriptionId} class="settings__hint">Java {KARAMON.javaMajor} est installé automatiquement s’il manque.</p>
  <div class="settings__java">
    <Select {items} value={choice} onchange={pick} label="Java" describedBy={descriptionId} class="settings__java-select" />
    {#if scanning}
      <span class="settings__java-scan"><Spinner size={16} label="Recherche de Java" /></span>
    {:else}
      <IconButton glyph="refresh" label="Rescanner Java" onclick={() => void scan(true)} />
    {/if}
  </div>
  {#if custom}
    <TextField
      label="Chemin de Java"
      value={javaPath}
      oninput={(value) => editSetting('javaPath', value)}
      placeholder="/chemin/vers/java"
      mono
      bind:element={pathInput}
    />
  {/if}
</div>
