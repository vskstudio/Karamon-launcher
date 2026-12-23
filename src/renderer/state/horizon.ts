import { signal } from '../util/reactive.svelte';
import type { HorizonState } from '../../ipc/contract';
import { api } from './api';

const HIDDEN: HorizonState = { available: false, installed: false };

export const horizon = signal<HorizonState>(HIDDEN);

export async function refreshHorizon(): Promise<void> {
  horizon.value = await api.horizonState().catch(() => HIDDEN);
}
