<script lang="ts">
  import emblem from '../../assets/brand/emblem.webp';
  import { config } from '../../state/config';
  import { navigate } from '../../state/navigation';
  import { activeAccount, openAccounts } from '../../state/session';
  import { avatarFallbackOf, skinUrlOf } from '../../state/skins';
  import { stats } from '../../state/stats';
  import { IconButton, SkinFace } from '../../ui';
  import { formatDuration, formatNumber, formatRelative } from '../../util/format';
  import ServerRow from './ServerRow.svelte';

  const account = $derived(activeAccount.value);
  const played = $derived(stats.value);
  const memoryMb = $derived(config.value?.memoryMb);
</script>

<section class="home-card home-profile" aria-label="Profil">
  <div class="home-profile__row">
    {#if account}
      <SkinFace skinUrl={skinUrlOf(account)} fallbackUrl={avatarFallbackOf(account)} size={36} />
    {:else}
      <img src={emblem} alt="" width={39} height={39} />
    {/if}
    <button type="button" class="home-profile__name" onclick={account ? () => navigate('account') : openAccounts}>
      {account?.name ?? 'Aucun compte'}
    </button>
    <IconButton
      glyph="swap"
      label={account ? 'Changer de compte' : 'Ajouter un compte'}
      onclick={openAccounts}
      class="home-profile__swap"
    />
  </div>
  <dl class="home-profile__row home-profile__stats">
    <div title={played?.lastPlayedAt ? `Dernière partie : ${formatRelative(played.lastPlayedAt)}` : undefined}>
      <dt>Temps de jeu</dt>
      <dd>{played ? formatDuration(played.totalPlayMs) : '…'}</dd>
    </div>
    <div>
      <dt>Sessions</dt>
      <dd>{played ? formatNumber(played.sessions) : '…'}</dd>
    </div>
    <div>
      <dt>Mémoire</dt>
      <dd>{memoryMb ? `${Math.round(memoryMb / 1024)} Go` : '…'}</dd>
    </div>
  </dl>
  <ServerRow />
</section>
