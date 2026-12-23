import { useEffect, useRef, useState } from 'preact/hooks';
import { destinations } from '../../app/destinations';
import { routeBadges } from '../../state/badges';
import { config, saveConfig } from '../../state/config';
import { lastStatus, toggleConsole } from '../../state/console';
import { packInfo } from '../../state/content';
import { activeClient } from '../../state/gameClient';
import { navigate } from '../../state/navigation';
import { countdownTo, currentSeason, formatCountdown, now } from '../../state/season';
import { serverState } from '../../state/server';
import { activeAccount } from '../../state/session';
import { activeTask, gameOpening, gameRunning, play, playError, playJava, taskProgress } from '../../state/tasks';
import { Badge, Glyph, toast } from '../../ui';
import { useOverlayLayer } from '../../ui/overlayStack';
import { ClientSwitch } from './ClientSwitch';
import { playState } from './playState';

const DRAWER_ID = 'home-menu';

function SeasonLink() {
  const countdown = countdownTo(currentSeason.endsAt, now.value);
  if (!countdown) return null;
  return (
    <button type="button" class="home-play__season" onClick={() => navigate('wiki', currentSeason.wikiSlug)}>
      Fin de la {currentSeason.name.toLowerCase()} dans {formatCountdown(countdown)}
    </button>
  );
}

function CloseOnStart() {
  const checked = config.value?.closeLauncherOnGameStart ?? false;
  const toggle = async () => {
    try {
      await saveConfig({ closeLauncherOnGameStart: !checked });
    } catch (error) {
      toast(error instanceof Error ? error.message : String(error), 'error');
    }
  };
  return (
    <button
      type="button"
      role="switch"
      class="home-play__close"
      aria-checked={checked}
      disabled={!config.value}
      onClick={() => void toggle()}
    >
      Fermer le launcher au lancement du jeu
      <span class="home-play__switch" aria-hidden="true" />
    </button>
  );
}

function Drawer({ close }: { close: () => void }) {
  const badges = routeBadges.value;
  return (
    <nav id={DRAWER_ID} class="home-card home-drawer" aria-label="Navigation principale">
      {destinations.map(({ id, label }) => {
        const badge = badges[id];
        return (
          <button
            key={id}
            type="button"
            class="home-drawer__item"
            aria-current={id === 'home' ? 'page' : undefined}
            onClick={() => {
              close();
              navigate(id);
            }}
          >
            {label}
            {badge ? <Badge tone={/^\d+$/.test(badge) ? 'accent' : 'gold'}>{badge}</Badge> : null}
          </button>
        );
      })}
      <button
        type="button"
        class="home-drawer__item"
        onClick={() => {
          close();
          toggleConsole();
        }}
      >
        Console
      </button>
    </nav>
  );
}

export function PlayBlock() {
  const [open, setOpen] = useState(false);
  const blockRef = useRef<HTMLDivElement>(null);
  const menuRef = useRef<HTMLButtonElement>(null);
  const close = () => {
    setOpen(false);
    menuRef.current?.focus();
  };
  useOverlayLayer(open, close);

  useEffect(() => {
    if (!open) return;
    const onPointerDown = ({ target }: PointerEvent) => {
      if (target instanceof Node && !blockRef.current?.contains(target)) setOpen(false);
    };
    document.addEventListener('pointerdown', onPointerDown);
    return () => document.removeEventListener('pointerdown', onPointerDown);
  }, [open]);

  const pack = packInfo.value;
  const { kind, label, status } = playState({
    task: activeTask.value,
    progress: taskProgress.value,
    lastStatus: lastStatus.value,
    error: playError.value,
    running: gameRunning.value,
    opening: gameOpening.value,
    signedIn: activeAccount.value !== null,
    server: serverState.value,
    outdatedPack: pack?.upToDate === false ? pack.version : null,
  });
  const busy = kind === 'busy';
  const offersJava = kind === 'error' && activeClient.value === 'horizon';

  return (
    <div class="home-play" ref={blockRef}>
      <SeasonLink />
      <p class="home-play__status" role="status">
        {status}
      </p>
      <ClientSwitch />
      <div class="home-play__actions">
        <button
          type="button"
          class={`home-play__button is-${kind}`}
          style={busy ? { '--progress': `${taskProgress.value}%` } : undefined}
          disabled={busy}
          aria-busy={busy || undefined}
          onClick={() => void play()}
        >
          {label}
        </button>
        <button
          ref={menuRef}
          type="button"
          class="home-play__menu"
          aria-label="Menu"
          aria-expanded={open}
          aria-controls={DRAWER_ID}
          onClick={() => setOpen(!open)}
        >
          <Glyph name="menu" size={24} strokeWidth={1.75} />
        </button>
      </div>
      {offersJava ? (
        <button type="button" class="home-play__java" onClick={() => void playJava()}>
          Jouer avec le client Java
        </button>
      ) : null}
      {open ? <Drawer close={close} /> : null}
      <CloseOnStart />
    </div>
  );
}
