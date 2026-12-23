import { computed } from '../util/reactive.svelte';
import type { GameClient } from '../../shared/GameClient';
import { config, saveConfig } from './config';
import { horizon } from './horizon';
import { activeAccount } from './session';
import { editSetting } from './settings';

export const isOffline = computed(() => activeAccount.value?.kind === 'offline');

export const activeClient = computed<GameClient>(() =>
  config.value?.client === 'horizon' && horizon.value.available && !isOffline.value ? 'horizon' : 'java',
);

export async function chooseClient(client: GameClient): Promise<void> {
  await saveConfig({ client });
  editSetting('client', client);
}
