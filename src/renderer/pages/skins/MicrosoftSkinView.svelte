<script lang="ts">
  import type { MinecraftProfile } from '../../../ipc/contract';
  import { api } from '../../state/api';
  import { Button, PageHeader, Panel } from '../../ui';
  import SkinPreview from './SkinPreview.svelte';
  import { detectModel } from './skinRender';

  interface MicrosoftSkinViewProps {
    profile: MinecraftProfile;
    current: HTMLImageElement | null;
    currentLoading: boolean;
  }

  const MINECRAFT_SKIN_EDITOR_URL = 'https://www.minecraft.net/msaprofile/mygames/editskin';

  const { profile, current, currentLoading }: MicrosoftSkinViewProps = $props();
  const model = $derived(current ? detectModel(current) : 'classic');
</script>

<SkinPreview image={current} {model} loading={currentLoading} emptyText="Pas de skin à afficher pour ce profil." />
<div class="skins__panel">
  <PageHeader title="Skins" />
  <Panel class="skins__apply">
    <div class="skins__apply-text">
      <strong>Skin de {profile.name}</strong>
      <span>
        {current
          ? 'Un changement s’affiche en jeu tout de suite, et ici au prochain démarrage du launcher.'
          : 'Ton profil Minecraft n’a pas de skin personnalisé, ou il n’a pas pu être chargé.'}
      </span>
    </div>
    <div class="skins__apply-actions">
      <Button variant="primary" glyph="external" onclick={() => void api.openExternal(MINECRAFT_SKIN_EDITOR_URL)}>
        Changer sur minecraft.net
      </Button>
    </div>
  </Panel>
</div>
