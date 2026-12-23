import { useState } from 'preact/hooks';
import type { GameClient } from '../../../shared/GameClient';
import { api } from '../../state/api';
import { horizon, refreshHorizon } from '../../state/horizon';
import { activeAccount } from '../../state/session';
import { activeTask, isBusy, repairHorizon } from '../../state/tasks';
import { Button, Panel, Segmented, SettingRow, toast, type SegmentedItem } from '../../ui';
import { ConfirmDialog } from '../../ui/components/ConfirmDialog';
import type { FieldContext } from './fields';

const ITEMS: readonly SegmentedItem<GameClient>[] = [
  { value: 'java', label: 'Java' },
  { value: 'horizon', label: 'Horizon', badge: <span class="settings__recommended">Recommandé</span> },
];

const DESCRIPTIONS: Readonly<Record<GameClient, string>> = {
  java: 'Le client Minecraft habituel, avec tous les mods, les shaders et les menus de Karamon.',
  horizon: 'Un client écrit en Rust, pensé pour être plus fluide. Il s’installe à côté du client Java, sans y toucher.',
};

function HorizonMaintenance() {
  const [confirming, setConfirming] = useState(false);
  const repairing = activeTask.value === 'repair';

  const uninstall = async () => {
    try {
      await api.uninstallHorizon();
      toast('Horizon est désinstallé.');
    } catch (error) {
      toast(error instanceof Error ? error.message : String(error), 'error');
    }
    await refreshHorizon();
  };

  return (
    <SettingRow
      title="Installation d’Horizon"
      description="Réparer réinstalle Horizon et garde tes réglages. Désinstaller supprime tout son dossier, le client Java reste en place."
      control={({ descriptionId }) => (
        <>
          <Button
            loading={repairing}
            disabled={isBusy.value && !repairing}
            describedBy={descriptionId}
            onClick={() => void repairHorizon().then(refreshHorizon)}
          >
            Réparer
          </Button>
          <Button variant="ghost" disabled={isBusy.value} describedBy={descriptionId} onClick={() => setConfirming(true)}>
            Désinstaller
          </Button>
          <ConfirmDialog
            open={confirming}
            title="Désinstaller Horizon ?"
            description="Le dossier d’Horizon et ses réglages sont supprimés. Le client Java n’est pas touché."
            confirmLabel="Désinstaller"
            danger
            onConfirm={uninstall}
            onClose={() => setConfirming(false)}
          />
        </>
      )}
    />
  );
}

export function ClientPanel({ draft, edit }: FieldContext) {
  if (!horizon.value.available) return null;
  return (
    <Panel padding="lg" title="Client de jeu">
      <div class="settings__fields">
        <div class="settings__block">
          <p class="settings__hint">{DESCRIPTIONS[draft.client]}</p>
          <div class="settings__presets">
            <Segmented items={ITEMS} value={draft.client} onChange={(client) => edit('client', client)} label="Client de jeu" size="sm" />
          </div>
          {activeAccount.value?.kind === 'offline' ? (
            <p class="settings__hint settings__hint--warning">
              Ton compte hors ligne joue avec le client Java : Horizon demande un compte Microsoft qui possède Minecraft Java.
            </p>
          ) : null}
        </div>
        {horizon.value.installed ? <HorizonMaintenance /> : null}
      </div>
    </Panel>
  );
}
