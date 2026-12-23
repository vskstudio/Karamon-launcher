<script lang="ts">
  import { config, saveConfig } from '../../state/config';
  import { toast } from '../../ui';

  const checked = $derived(config.value?.closeLauncherOnGameStart ?? false);

  async function toggle(): Promise<void> {
    try {
      await saveConfig({ closeLauncherOnGameStart: !checked });
    } catch (error) {
      toast(error instanceof Error ? error.message : String(error), 'error');
    }
  }
</script>

<button type="button" role="switch" class="home-play__close" aria-checked={checked} disabled={!config.value} onclick={() => void toggle()}>
  Fermer le launcher au lancement du jeu
  <span class="home-play__switch" aria-hidden="true"></span>
</button>
