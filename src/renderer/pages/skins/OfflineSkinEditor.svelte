<script lang="ts">
  import type { MinecraftProfile } from '../../../ipc/contract';
  import { api } from '../../state/api';
  import { applySession } from '../../state/session';
  import { forgetSkin } from '../../state/skins';
  import { Button, cx, PageHeader, Panel, Segmented, SettingRow, type SegmentedItem } from '../../ui';
  import { readSkinFile, type ImportedSkin } from './readSkinFile';
  import SkinPreview from './SkinPreview.svelte';
  import { detectModel, type SkinModel } from './skinRender';

  interface OfflineSkinEditorProps {
    profile: MinecraftProfile;
    current: HTMLImageElement | null;
    currentLoading: boolean;
  }

  interface Status {
    text: string;
    tone: 'ok' | 'error';
  }

  type Change = 'apply' | 'reset';

  const modelItems: readonly SegmentedItem<SkinModel>[] = [
    { value: 'classic', label: 'Classique' },
    { value: 'slim', label: 'Fin' },
  ];

  const { profile, current, currentLoading }: OfflineSkinEditorProps = $props();
  let fileInput: HTMLInputElement;
  let imported = $state.raw<ImportedSkin | null>(null);
  let status = $state.raw<Status | null>(null);
  let busy = $state<Change | null>(null);
  const shown = $derived(imported?.image ?? current);
  let model = $derived<SkinModel>(shown ? detectModel(shown) : 'classic');

  async function importFile(file: File): Promise<void> {
    imported = null;
    status = null;
    const result = await readSkinFile(file);
    if (!result.ok) {
      status = { text: result.error, tone: 'error' };
      return;
    }
    imported = result.skin;
    status = { text: 'Voilà ton skin. Choisis la largeur des bras, puis applique-le.', tone: 'ok' };
  }

  function takeChosenFile(): void {
    const file = fileInput.files?.[0];
    fileInput.value = '';
    if (file) void importFile(file);
  }

  async function change(kind: Change, call: () => Promise<void>, message: string): Promise<void> {
    if (busy) return;
    busy = kind;
    try {
      await call();
    } catch (error) {
      status = { text: error instanceof Error ? error.message : String(error), tone: 'error' };
      return;
    } finally {
      busy = null;
    }
    forgetSkin(profile.id);
    imported = null;
    status = null;
    applySession(await api.authGetSession(), message);
  }

  async function apply(): Promise<void> {
    if (!imported) return;
    const request = { name: profile.name, png: imported.png, model };
    await change('apply', () => api.skinOfflineSet(request), 'Skin enregistré : tu le porteras dès ta prochaine connexion au serveur.');
  }

  async function reset(): Promise<void> {
    await change(
      'reset',
      () => api.skinOfflineReset(profile.name),
      'Skin par défaut à ta prochaine connexion (celui d’Ely.by ou TLauncher, sinon Steve).',
    );
  }
</script>

<SkinPreview
  image={shown}
  {model}
  loading={currentLoading}
  emptyText="Aucun skin choisi : le serveur prend celui d’Ely.by ou TLauncher, sinon Steve."
/>
<div class="skins__panel">
  <PageHeader
    eyebrow="Apparence"
    title="Skins"
    description="Le skin de {profile.name}, compte sans licence. Le serveur le reçoit à ta prochaine connexion, une fois ton mot de passe vérifié."
  />
  <Panel title="Importer un skin">
    <div class="skins__import">
      <Button glyph="upload" onclick={() => fileInput.click()}>Choisir un fichier .png</Button>
      <span class="skins__hint">64 × 64 ou 64 × 32 pixels, 32 Ko au plus.</span>
    </div>
    <input
      bind:this={fileInput}
      type="file"
      accept="image/png"
      class="visually-hidden"
      tabindex="-1"
      aria-hidden="true"
      onchange={takeChosenFile}
    />
    <p class={cx('skins__status', status && `skins__status--${status.tone}`)} role="status">{status?.text ?? ''}</p>
    <SettingRow title="Largeur des bras">
      {#snippet control()}
        <Segmented items={modelItems} value={model} onchange={(value) => (model = value)} label="Largeur des bras" size="sm" />
      {/snippet}
    </SettingRow>
  </Panel>
  <Panel class="skins__apply">
    <div class="skins__apply-text">
      <strong>{imported ? `Nouveau skin : ${imported.fileName}` : 'Skin actuel'}</strong>
      {#if imported}
        <span>Pas encore appliqué. Il remplacera ton skin actuel.</span>
      {:else if !current}
        <span>Aucun skin choisi pour ce compte.</span>
      {/if}
    </div>
    <div class="skins__apply-actions">
      <Button variant="ghost" loading={busy === 'reset'} disabled={busy === 'apply'} onclick={() => void reset()}>Réinitialiser</Button>
      <Button variant="primary" loading={busy === 'apply'} disabled={!imported || busy === 'reset'} onclick={() => void apply()}>
        Appliquer
      </Button>
    </div>
  </Panel>
</div>
