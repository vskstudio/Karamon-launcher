<script lang="ts">
  import { untrack } from 'svelte';
  import { config, system } from '../../state/config';
  import { refreshHorizon } from '../../state/horizon';
  import { draftSettings, editSetting } from '../../state/settings';
  import { Page, PageHeader, Spinner, Tag, TextField } from '../../ui';
  import ActivityPanel from './ActivityPanel.svelte';
  import ClientPanel from './ClientPanel.svelte';
  import GraphicsField from './GraphicsField.svelte';
  import JavaField from './JavaField.svelte';
  import JvmField from './JvmField.svelte';
  import MaintenancePanel from './MaintenancePanel.svelte';
  import MemoryField from './MemoryField.svelte';
  import SaveBar from './SaveBar.svelte';
  import SecondMemoryField from './SecondMemoryField.svelte';
  import { sectionAnchor } from './sectionAnchor';
  import SettingsSection from './SettingsSection.svelte';
  import SwitchField from './SwitchField.svelte';
  import SystemPanel from './SystemPanel.svelte';
  import VersionPanel from './VersionPanel.svelte';
  import './settings.css';

  interface SettingsPageProps {
    param: string | null;
  }

  const { param }: SettingsPageProps = $props();
  const draft = $derived(draftSettings.value);
  const loaded = $derived(draft !== null);

  $effect(() => {
    if (config.value) untrack(() => void refreshHorizon());
  });

  $effect(() => {
    if (!param || !loaded) return;
    document.getElementById(sectionAnchor(param))?.scrollIntoView({ block: 'start', behavior: 'smooth' });
  });
</script>

<Page label="Réglages" class="settings">
  <PageHeader title="Réglages" description={draft ? 'Mémoire, Java, dossiers du jeu et comportement du launcher.' : undefined} />
  {#if draft}
    <div class="settings__columns">
      <div class="settings__column">
        <ClientPanel {draft} />
        <SettingsSection id="memory" title="Mémoire">
          <MemoryField {draft} />
          <SecondMemoryField {draft} />
          <JvmField args={draft.jvmArgs} />
        </SettingsSection>
        <SettingsSection id="graphics" title="Qualité graphique">
          {#snippet actions()}
            {#if system.value?.lowEndReasons.length}<Tag tone="warning">Léger conseillé pour ce PC</Tag>{/if}
          {/snippet}
          <GraphicsField preset={draft.graphicsPreset} />
        </SettingsSection>
        <SettingsSection id="game" title="Jeu">
          <SwitchField
            {draft}
            key="disableSodium"
            title="Désactiver Sodium"
            description="Si le jeu plante ou reste bloqué au démarrage. Coupe aussi Iris (plus de shaders), Voxy (plus de terrain lointain), Sodium Extra et Reese’s Sodium Options, donc moins de FPS. Pris en compte au prochain lancement, décoche pour tout remettre."
          />
          <SwitchField
            {draft}
            key="closeLauncherOnGameStart"
            title="Fermer le launcher au lancement du jeu"
            description="Il se rouvre quand tu quittes Minecraft."
          />
        </SettingsSection>
      </div>
      <div class="settings__column">
        <SettingsSection id="java" title="Java et dossiers">
          <JavaField javaPath={draft.javaPath} />
          <div class="settings__block">
            <TextField
              label="Dossier du jeu"
              value={draft.mcGameDir}
              oninput={(value) => editSetting('mcGameDir', value)}
              placeholder="Dossier du launcher (par défaut)"
              mono
            />
          </div>
        </SettingsSection>
        <SettingsSection id="launcher" title="Launcher">
          <SwitchField
            {draft}
            key="autoSendReports"
            title="Envoyer automatiquement les rapports de problème"
            description="Après un crash ou un échec de lancement, les logs anonymisés partent à l’équipe Karamon sans te le demander. Décoché, le launcher te pose la question à chaque fois."
          />
          <SwitchField {draft} key="devMode" title="Mode développement">
            {#snippet description()}
              Affiche « Serveurs (dev) » sur l’écran titre pour rejoindre un serveur local. Aussi avec <code class="mono">--dev</code>.
            {/snippet}
          </SwitchField>
        </SettingsSection>
        <VersionPanel />
        <SystemPanel />
        <ActivityPanel />
        <MaintenancePanel />
      </div>
    </div>
    <SaveBar />
  {:else}
    <div class="settings__loading"><Spinner label="Chargement des réglages" /></div>
  {/if}
</Page>
