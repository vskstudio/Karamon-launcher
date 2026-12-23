<script lang="ts">
  import { onDestroy } from 'svelte';
  import type { MinecraftProfile, NameStatus } from '../../../ipc/contract';
  import { OFFLINE_NAME_MAX, OFFLINE_NAME_TAKEN, offlineNameProblem } from '../../../shared/OfflineName';
  import { accountsDialogView, closeAccountsDialog } from '../../state/accounts';
  import { api } from '../../state/api';
  import { applySession } from '../../state/session';
  import { Button, Dialog, PixelIcon, TextField } from '../../ui';
  import './accounts.css';

  interface Hint {
    text: string;
    tone: 'dim' | 'ok' | 'warn' | 'error';
  }

  type OfflineLogin = { ok: true; profile: MinecraftProfile } | { ok: false; error: string };

  const NAME_CHECK_DELAY_MS = 450;

  let name = $state('');
  let hint = $state.raw<Hint>({ text: 'De 3 à 16 caractères : lettres, chiffres et _.', tone: 'dim' });
  let taken = $state(false);
  let sending = $state(false);
  let input = $state<HTMLInputElement | null>(null);
  let checkId = 0;
  let checkTimer: ReturnType<typeof setTimeout> | undefined;
  const canSend = $derived(offlineNameProblem(name) === null && !taken && !sending);

  function hintForCheck(result: NameStatus): Hint {
    if (result === 'taken') return { text: `${OFFLINE_NAME_TAKEN} Si c’est le tien, connecte-toi avec Microsoft.`, tone: 'warn' };
    if (result === 'free') return { text: 'Pseudo libre.', tone: 'ok' };
    return { text: 'Mojang ne répond pas, impossible de vérifier ce pseudo. Tu peux continuer.', tone: 'dim' };
  }

  function cancelCheck(): void {
    checkId++;
    clearTimeout(checkTimer);
  }

  async function checkAvailability(candidate: string): Promise<void> {
    const id = checkId;
    const result = await api.authCheckName(candidate).catch((): NameStatus => 'unknown');
    if (id !== checkId) return;
    taken = result === 'taken';
    hint = hintForCheck(result);
  }

  function changeName(value: string): void {
    name = value;
    cancelCheck();
    taken = false;
    const problem = offlineNameProblem(value);
    if (problem) {
      hint = { text: problem, tone: value.length === 0 ? 'dim' : 'error' };
      return;
    }
    hint = { text: 'Vérification du pseudo…', tone: 'dim' };
    checkTimer = setTimeout(() => void checkAvailability(value), NAME_CHECK_DELAY_MS);
  }

  async function loginOffline(): Promise<OfflineLogin> {
    try {
      return { ok: true, profile: await api.authLoginOffline(name) };
    } catch (error) {
      return { ok: false, error: error instanceof Error ? error.message : String(error) };
    }
  }

  async function send(): Promise<void> {
    if (!canSend) return;
    cancelCheck();
    sending = true;
    const result = await loginOffline();
    sending = false;
    if (!result.ok) {
      taken = result.error === OFFLINE_NAME_TAKEN;
      hint = { text: result.error, tone: 'error' };
      input?.focus();
      return;
    }
    closeAccountsDialog();
    applySession(await api.authGetSession(), `Connecté en tant que ${result.profile.name}, sans compte Microsoft.`);
  }

  onDestroy(cancelCheck);
</script>

<Dialog open onclose={closeAccountsDialog} title="Jouer sans compte Microsoft">
  <TextField
    label="Pseudo"
    value={name}
    oninput={changeName}
    placeholder="Ton pseudo"
    maxLength={OFFLINE_NAME_MAX}
    focusWhenOpened
    bind:element={input}
    onenter={() => void send()}
    hint={hint.text}
    error={hint.tone === 'error' ? hint.text : null}
    class="accounts-name accounts-name--{hint.tone}"
  />
  <ul class="accounts-explain">
    <li>
      <PixelIcon name="lock" size={18} />
      <span>Ton compte Karamon sera protégé par un mot de passe que le jeu te demandera à la connexion.</span>
    </li>
    <li>
      <PixelIcon name="players" size={18} />
      <span>Ton skin se choisit dans la page Skins du launcher, sinon il vient d’Ely.by ou TLauncher, ou de /skin en jeu.</span>
    </li>
  </ul>
  {#snippet footer()}
    <Button variant="ghost" onclick={() => (accountsDialogView.value = 'list')}>Retour</Button>
    <Button variant="primary" loading={sending} disabled={!canSend} onclick={() => void send()}>
      {sending ? 'Vérification…' : 'Continuer'}
    </Button>
  {/snippet}
</Dialog>
