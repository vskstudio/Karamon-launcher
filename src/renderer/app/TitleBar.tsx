import { useRef, useState } from 'preact/hooks';
import logo from '../assets/brand/logo.webp';
import { system } from '../state/config';
import { navigate } from '../state/navigation';
import { accountKindLabel, requestLogout, selectAccount } from '../state/accounts';
import { accounts, activeAccount, openAccounts } from '../state/session';
import { avatarFallbackOf, skinUrlOf } from '../state/skins';
import { Glyph, Menu, MenuItem, MenuSeparator, PixelIcon, SkinFace } from '../ui';
import { WindowButtons } from './WindowButtons';

const ACCOUNT_MENU_ID = 'account-menu';

function AccountChip() {
  const anchorRef = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);
  const active = activeAccount.value;

  if (!active) {
    return (
      <button type="button" class="titlebar__account" onClick={openAccounts}>
        <SkinFace skinUrl={null} size={24} />
        <span>Se connecter</span>
      </button>
    );
  }

  const close = () => setOpen(false);
  return (
    <>
      <button
        ref={anchorRef}
        type="button"
        class="titlebar__account"
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={ACCOUNT_MENU_ID}
        onClick={() => setOpen(!open)}
      >
        <SkinFace skinUrl={skinUrlOf(active)} fallbackUrl={avatarFallbackOf(active)} size={24} />
        <span>{active.name}</span>
        <Glyph name="chevronDown" size={14} />
      </button>
      <Menu open={open} onClose={close} anchorRef={anchorRef} label="Comptes" id={ACCOUNT_MENU_ID}>
        {accounts.value.map((profile) => (
          <MenuItem
            key={profile.id}
            checked={profile.id === active.id}
            leading={<SkinFace skinUrl={skinUrlOf(profile)} fallbackUrl={avatarFallbackOf(profile)} size={30} />}
            onSelect={() => {
              close();
              if (profile.id !== active.id) void selectAccount(profile);
            }}
          >
            <strong>{profile.name}</strong>
            <span class="titlebar__account-kind">{accountKindLabel(profile.kind)}</span>
          </MenuItem>
        ))}
        <MenuSeparator />
        <MenuItem
          glyph="user"
          onSelect={() => {
            close();
            navigate('account');
          }}
        >
          Mon compte
        </MenuItem>
        <MenuItem
          glyph="plus"
          onSelect={() => {
            close();
            openAccounts();
          }}
        >
          Ajouter un compte
        </MenuItem>
        <MenuItem
          glyph="logout"
          tone="danger"
          onSelect={() => {
            close();
            requestLogout(active);
          }}
        >
          Se déconnecter
        </MenuItem>
      </Menu>
    </>
  );
}

export function TitleBar() {
  const version = system.value?.appVersion;
  return (
    <header class="titlebar">
      <div class="titlebar__brand">
        <button type="button" aria-label="Accueil" onClick={() => navigate('home')}>
          <img src={logo} alt="" height={36} />
        </button>
        {version ? <span class="titlebar__version">Launcher {version}</span> : null}
      </div>
      <div class="titlebar__actions">
        <button type="button" class="titlebar__lumis" onClick={() => navigate('shop')}>
          <PixelIcon name="lumis" size={16} />
          <span>Lumis</span>
        </button>
        <AccountChip />
        <span class="titlebar__divider" aria-hidden="true" />
        <div class="titlebar__window">
          <WindowButtons class="titlebar__window-button" />
        </div>
      </div>
    </header>
  );
}
