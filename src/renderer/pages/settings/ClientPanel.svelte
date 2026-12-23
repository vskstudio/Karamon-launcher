<script lang="ts">
  import type { GameClient } from '../../../shared/GameClient';
  import { horizon } from '../../state/horizon';
  import { activeAccount } from '../../state/session';
  import { editSetting, type SettingsDraft } from '../../state/settings';
  import { Panel, Segmented, type SegmentedItem } from '../../ui';
  import HorizonMaintenance from './HorizonMaintenance.svelte';

  interface ClientPanelProps {
    draft: SettingsDraft;
  }

  const { draft }: ClientPanelProps = $props();

  const items: readonly SegmentedItem<GameClient>[] = [
    { value: 'java', label: 'Java' },
    { value: 'horizon', label: 'Horizon', badge: recommended },
  ];

  const descriptions: Readonly<Record<GameClient, string>> = {
    java: 'Le client Minecraft habituel, avec tous les mods, les shaders et les menus de Karamon.',
    horizon: 'Un client écrit en Rust, pensé pour être plus fluide. Il s’installe à côté du client Java, sans y toucher.',
  };
</script>

{#snippet recommended()}<span class="settings__recommended">Recommandé</span>{/snippet}

{#if horizon.value.available}
  <Panel padding="lg" title="Client de jeu">
    <div class="settings__fields">
      <div class="settings__block">
        <p class="settings__hint">{descriptions[draft.client]}</p>
        <div class="settings__presets">
          <Segmented {items} value={draft.client} onchange={(client) => editSetting('client', client)} label="Client de jeu" size="sm" />
        </div>
        {#if activeAccount.value?.kind === 'offline'}
          <p class="settings__hint settings__hint--warning">
            Ton compte hors ligne joue avec le client Java : Horizon demande un compte Microsoft qui possède Minecraft Java.
          </p>
        {/if}
      </div>
      {#if horizon.value.installed}<HorizonMaintenance />{/if}
    </div>
  </Panel>
{/if}
