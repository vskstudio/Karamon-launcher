import { useEffect, useState } from 'preact/hooks';
import { KARAMON, serverAddress } from '../../../shared/Karamon';
import emblem from '../../assets/brand/emblem.webp';
import { config } from '../../state/config';
import { navigate } from '../../state/navigation';
import { peakPlayers, playerHistory, serverPing, serverState } from '../../state/server';
import { activeAccount, openAccounts } from '../../state/session';
import { avatarFallbackOf, skinUrlOf } from '../../state/skins';
import { stats } from '../../state/stats';
import { Glyph, IconButton, SkinFace, Sparkline, StatusDot, toast } from '../../ui';
import { formatDuration, formatNumber, formatRelative } from '../../util/format';

const COPIED_MARK_MS = 2000;
const DETAILS_ID = 'home-server-details';

function ServerRow() {
  const [copied, setCopied] = useState(false);
  const [open, setOpen] = useState(false);
  const ping = serverPing.value;
  const state = serverState.value;
  const address = serverAddress(config.value?.server ?? KARAMON.server);

  const copyAddress = async () => {
    try {
      await navigator.clipboard.writeText(address);
      setCopied(true);
    } catch {
      toast('Copie impossible.', 'error');
    }
  };

  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(false), COPIED_MARK_MS);
    return () => clearTimeout(timer);
  }, [copied]);

  return (
    <>
      <div class="home-server">
        <button type="button" class="home-server__address" title="Copier l’adresse" onClick={() => void copyAddress()}>
          <span>{address}</span>
          <Glyph name={copied ? 'check' : 'copy'} size={13} />
          <span class="visually-hidden" role="status">
            {copied ? 'Adresse copiée' : ''}
          </span>
        </button>
        <button type="button" class="home-server__state" aria-expanded={open} aria-controls={DETAILS_ID} onClick={() => setOpen(!open)}>
          <StatusDot tone={state === 'online' ? 'success' : state === 'offline' ? 'danger' : 'neutral'} pulse={state === 'unknown'} />
          {ping?.online ? `${formatNumber(ping.players)} en ligne` : state === 'offline' ? 'Hors ligne' : 'Vérification…'}
          <Glyph name="chevronDown" size={14} class="home-server__chevron" />
        </button>
      </div>
      <div id={DETAILS_ID} class="home-server__details" hidden={!open}>
        <span>Pic de cette session : {formatNumber(peakPlayers.value)}</span>
        {playerHistory.value.length >= 2 ? (
          <Sparkline values={playerHistory.value} label="Joueurs connectés pendant cette session" height={32} />
        ) : null}
      </div>
    </>
  );
}

export function ProfileCard() {
  const account = activeAccount.value;
  const played = stats.value;
  const memoryMb = config.value?.memoryMb;
  return (
    <section class="home-card home-profile" aria-label="Profil">
      <div class="home-profile__row">
        {account ? (
          <SkinFace skinUrl={skinUrlOf(account)} fallbackUrl={avatarFallbackOf(account)} size={36} />
        ) : (
          <img src={emblem} alt="" width={39} height={39} />
        )}
        <button type="button" class="home-profile__name" onClick={account ? () => navigate('account') : openAccounts}>
          {account?.name ?? 'Aucun compte'}
        </button>
        <IconButton
          glyph="swap"
          label={account ? 'Changer de compte' : 'Ajouter un compte'}
          onClick={openAccounts}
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
  );
}
