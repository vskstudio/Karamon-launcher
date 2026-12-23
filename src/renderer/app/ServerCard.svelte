<script lang="ts">
  import { KARAMON } from '../../shared/Karamon';
  import { config } from '../state/config';
  import { serverPing, serverState } from '../state/server';
  import { PixelIcon, StatusDot } from '../ui';

  const ping = $derived(serverPing.value);
  const reachability = $derived(serverState.value);
  const host = $derived(config.value?.server.host ?? KARAMON.server.host);
</script>

<div class="sidebar__server surface">
  <div class="sidebar__server-row">
    <span class="sidebar__server-host">
      <StatusDot
        tone={reachability === 'online' ? 'success' : reachability === 'offline' ? 'danger' : 'neutral'}
        pulse={reachability === 'unknown'}
      />
      {host}
    </span>
  </div>
  <div class="sidebar__server-row sidebar__server-players">
    <PixelIcon name="players" size={16} />
    {#if ping?.online}
      <span><strong class="num">{ping.players}</strong> {ping.players > 1 ? 'joueurs' : 'joueur'} en ligne</span>
    {:else}
      <span>{reachability === 'offline' ? 'Serveur hors ligne' : 'Vérification…'}</span>
    {/if}
  </div>
</div>
