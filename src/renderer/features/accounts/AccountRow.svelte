<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { MinecraftProfile } from '../../../ipc/contract';
  import { accountKindLabel } from '../../state/accounts';
  import { avatarFallbackOf, skinUrlOf } from '../../state/skins';
  import { Glyph, SkinFace } from '../../ui';
  import './accounts.css';

  interface AccountRowProps {
    profile: MinecraftProfile;
    active: boolean;
    actions?: Snippet;
  }

  const { profile, active, actions }: AccountRowProps = $props();
</script>

<li class="account-row">
  <SkinFace skinUrl={skinUrlOf(profile)} fallbackUrl={avatarFallbackOf(profile)} size={34} />
  <span class="account-row__text">
    <span class="account-row__name">
      {profile.name}
      {#if active}<Glyph name="check" size={14} strokeWidth={3} class="account-row__check" />{/if}
    </span>
    <span class="account-row__kind">
      {accountKindLabel(profile.kind)}{#if active}<span class="visually-hidden">, compte actif</span>{/if}
    </span>
  </span>
  {#if actions}<span class="account-row__actions">{@render actions()}</span>{/if}
</li>
