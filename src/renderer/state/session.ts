import { signal } from '../util/reactive.svelte';
import type { AuthSessionResult, MinecraftProfile } from '../../ipc/contract';
import { toast } from '../ui';
import { api } from './api';
import { log } from './console';

export const activeAccount = signal<MinecraftProfile | null>(null);
export const accounts = signal<MinecraftProfile[]>([]);
export const accountsDialogOpen = signal(false);

export function applySession(session: AuthSessionResult, message?: string): void {
  activeAccount.value = session.active;
  accounts.value = session.accounts;
  if (message) {
    toast(message);
    log(message, 'success');
  }
}

export async function refreshSession(): Promise<void> {
  applySession(await api.authGetSession());
}

export function openAccounts(): void {
  accountsDialogOpen.value = true;
}
