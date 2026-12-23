<script lang="ts">
  import { accountKindLabel, requestLogout, selectAccount } from '../state/accounts';
  import { navigate } from '../state/navigation';
  import { accounts, activeAccount, openAccounts } from '../state/session';
  import { avatarFallbackOf, skinUrlOf } from '../state/skins';
  import { Glyph, Menu, MenuItem, MenuSeparator, SkinFace } from '../ui';

  const menuId = $props.id();
  const active = $derived(activeAccount.value);
  let anchor = $state<HTMLElement | null>(null);
  let open = $state(false);

  function closeThen(action: () => void): void {
    open = false;
    action();
  }
</script>

{#if active}
  <button
    bind:this={anchor}
    type="button"
    class="titlebar__account"
    aria-haspopup="menu"
    aria-expanded={open}
    aria-controls={open ? menuId : undefined}
    onclick={() => (open = !open)}
  >
    <SkinFace skinUrl={skinUrlOf(active)} fallbackUrl={avatarFallbackOf(active)} size={24} />
    <span>{active.name}</span>
    <Glyph name="chevronDown" size={14} />
  </button>
  <Menu {open} onclose={() => (open = false)} {anchor} label="Comptes" id={menuId}>
    {#each accounts.value as profile (profile.id)}
      <MenuItem
        checked={profile.id === active.id}
        onselect={() =>
          closeThen(() => {
            if (profile.id !== active.id) void selectAccount(profile);
          })}
      >
        {#snippet leading()}
          <SkinFace skinUrl={skinUrlOf(profile)} fallbackUrl={avatarFallbackOf(profile)} size={30} />
        {/snippet}
        <strong>{profile.name}</strong>
        <span class="titlebar__account-kind">{accountKindLabel(profile.kind)}</span>
      </MenuItem>
    {/each}
    <MenuSeparator />
    <MenuItem glyph="user" onselect={() => closeThen(() => navigate('account'))}>Mon compte</MenuItem>
    <MenuItem glyph="plus" onselect={() => closeThen(openAccounts)}>Ajouter un compte</MenuItem>
    <MenuItem glyph="logout" tone="danger" onselect={() => closeThen(() => requestLogout(active))}>Se déconnecter</MenuItem>
  </Menu>
{:else}
  <button type="button" class="titlebar__account" onclick={openAccounts}>
    <SkinFace skinUrl={null} size={24} />
    <span>Se connecter</span>
  </button>
{/if}
