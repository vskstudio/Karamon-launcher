<script lang="ts">
  import { api } from '../state/api';
  import {
    answerPotatoSuggestion,
    dismissRepairOffer,
    dismissUpdate,
    pendingUpdate,
    potatoSuggestion,
    repairOffer,
  } from '../state/notices';
  import { play } from '../state/tasks';
  import { Banner, Button } from '../ui';

  const update = $derived(pendingUpdate.value);
  const repair = $derived(repairOffer.value);
  const potato = $derived(potatoSuggestion.value);

  function playAgain(): void {
    dismissRepairOffer();
    void play();
  }
</script>

{#if update || repair || potato}
  <div class="notices">
    {#if update}
      <Banner pixel="gift">
        {#if update.install === 'download'}
          La version {update.version} du launcher est disponible.
        {:else}
          La mise à jour {update.version} est prête, elle s’installe au redémarrage.
        {/if}
        {#snippet actions()}
          <Button size="sm" variant="primary" onclick={() => api.installUpdate()}>
            {update.install === 'download' ? 'Télécharger' : 'Redémarrer'}
          </Button>
          <Button size="sm" variant="ghost" onclick={dismissUpdate}>Plus tard</Button>
        {/snippet}
      </Banner>
    {/if}
    {#if repair}
      <Banner pixel="key">
        {#if repair.result.ok}
          Le jeu a planté sur des fichiers abîmés. {repair.result.summary}
        {:else}
          Le jeu a planté sur des fichiers abîmés et la réparation a échoué.
        {/if}
        {#snippet actions()}
          <Button size="sm" variant="primary" onclick={playAgain}>Relancer</Button>
          <Button size="sm" variant="ghost" onclick={dismissRepairOffer}>Plus tard</Button>
        {/snippet}
      </Banner>
    {/if}
    {#if potato}
      <Banner pixel="lightning">
        Ton PC semble modeste ({potato.reasons.join(', ')}). Le préréglage graphique Léger coupe les shaders et allège le jeu.
        {#snippet actions()}
          <Button size="sm" variant="primary" onclick={() => void answerPotatoSuggestion(true)}>Passer en Léger</Button>
          <Button size="sm" variant="ghost" onclick={() => void answerPotatoSuggestion(false)}>Non merci</Button>
        {/snippet}
      </Banner>
    {/if}
  </div>
{/if}
