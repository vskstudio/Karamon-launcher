<script lang="ts">
  import { KARAMON, serverAddress } from '../../../shared/Karamon';
  import { config } from '../../state/config';
  import { peakPlayers, playerHistory, serverPing, serverState } from '../../state/server';
  import { Glyph, Sparkline, StatusDot, toast } from '../../ui';
  import { formatNumber } from '../../util/format';

  const COPIED_MARK_MS = 2000;

  const detailsId = $props.id();
  let copied = $state(false);
  let open = $state(false);
  const ping = $derived(serverPing.value);
  const reachability = $derived(serverState.value);
  const address = $derived(serverAddress(config.value?.server ?? KARAMON.server));

  async function copyAddress(): Promise<void> {
    try {
      await navigator.clipboard.writeText(address);
      copied = true;
    } catch {
      toast('Copie impossible.', 'error');
    }
  }

  $effect(() => {
    if (!copied) return;
    const timer = setTimeout(() => (copied = false), COPIED_MARK_MS);
    return () => clearTimeout(timer);
  });
</script>

<div class="home-server">
  <button type="button" class="home-server__address" title="Copier l’adresse" onclick={() => void copyAddress()}>
    <span>{address}</span>
    <Glyph name={copied ? 'check' : 'copy'} size={13} />
    <span class="visually-hidden" role="status">{copied ? 'Adresse copiée' : ''}</span>
  </button>
  <button type="button" class="home-server__state" aria-expanded={open} aria-controls={detailsId} onclick={() => (open = !open)}>
    <StatusDot
      tone={reachability === 'online' ? 'success' : reachability === 'offline' ? 'danger' : 'neutral'}
      pulse={reachability === 'unknown'}
    />
    {#if ping?.online}
      {formatNumber(ping.players)} en ligne
    {:else}
      {reachability === 'offline' ? 'Hors ligne' : 'Vérification…'}
    {/if}
    <Glyph name="chevronDown" size={14} class="home-server__chevron" />
  </button>
</div>
<div id={detailsId} class="home-server__details" hidden={!open}>
  <span>Pic de cette session : {formatNumber(peakPlayers.value)}</span>
  {#if playerHistory.value.length >= 2}
    <Sparkline values={playerHistory.value} label="Joueurs connectés pendant cette session" height={32} />
  {/if}
</div>
