<script lang="ts">
  import { stats } from '../../state/stats';
  import { Panel, Stat } from '../../ui';
  import { formatDuration, formatNumber, formatRelative, formatShortDate } from '../../util/format';

  const current = $derived(stats.value);
</script>

<Panel title="Temps de jeu" class="account__card">
  {#snippet actions()}<span class="account__scope">Sur ce PC</span>{/snippet}
  {#if !current}
    <p class="account__muted">Chargement…</p>
  {:else if current.sessions === 0}
    <p class="account__muted">Pas encore de partie lancée depuis ce launcher.</p>
  {:else}
    <div class="account__stats">
      <Stat label="Au total" value={formatDuration(current.totalPlayMs)} />
      <Stat label="Sessions" value={formatNumber(current.sessions)} />
      <Stat label="Première session" value={current.firstPlayedAt ? formatShortDate(current.firstPlayedAt) : 'Jamais'} />
      <Stat label="Dernière session" value={formatRelative(current.lastPlayedAt)} />
    </div>
  {/if}
</Panel>
