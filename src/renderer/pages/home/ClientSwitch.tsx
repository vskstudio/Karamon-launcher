import { HORIZON_PITCH } from '../../../shared/GameClient';
import { activeClient, chooseClient, isOffline } from '../../state/gameClient';
import { horizon } from '../../state/horizon';
import { gameRunning, isBusy } from '../../state/tasks';
import { toast } from '../../ui';
import { clientNote } from './clientNote';

const NOTE_ID = 'home-client-note';

export function ClientSwitch() {
  const { available, installed } = horizon.value;
  if (!available) return null;
  const client = activeClient.value;
  const onHorizon = client === 'horizon';
  const note = clientNote({ client, offline: isOffline.value, installed, running: gameRunning.value });
  const toggle = async () => {
    try {
      await chooseClient(onHorizon ? 'java' : 'horizon');
    } catch (error) {
      toast(error instanceof Error ? error.message : String(error), 'error');
    }
  };
  return (
    <div class="home-client">
      <p id={NOTE_ID} class="home-client__note">
        <span>{HORIZON_PITCH}</span> {note ? <span>{note}</span> : null}
      </p>
      <button
        type="button"
        role="switch"
        class="home-client__toggle"
        aria-label="Jouer avec Horizon (recommandé)"
        aria-checked={onHorizon}
        aria-describedby={NOTE_ID}
        disabled={isOffline.value || isBusy.value}
        onClick={() => void toggle()}
      >
        <span class={onHorizon ? undefined : 'is-active'}>Java</span>
        <span class="home-play__switch" aria-hidden="true" />
        <span class={onHorizon ? 'is-active' : undefined}>Horizon</span>
        <small>Recommandé</small>
      </button>
    </div>
  );
}
