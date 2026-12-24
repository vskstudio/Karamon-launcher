<script lang="ts">
  import { KARAMON } from '../../../shared/Karamon';
  import { loadCatalog } from '../../state/shop';
  import { Button, EmptyState } from '../../ui';
  import { openSiteShop } from './openSiteShop';

  interface UnavailableCatalogProps {
    failed: boolean;
  }

  const { failed }: UnavailableCatalogProps = $props();
</script>

<EmptyState pixel="shop" title={failed ? 'La boutique est momentanément indisponible' : 'Aucune offre pour le moment'}>
  {failed
    ? `Vérifie ta connexion, ou retrouve-la directement sur ${KARAMON.websiteHost}.`
    : `Reviens un peu plus tard, ou passe par ${KARAMON.websiteHost}.`}
  {#snippet actions()}
    <Button glyph="refresh" onclick={() => void loadCatalog(true)}>Réessayer</Button>
    <Button variant="ghost" glyph="external" onclick={openSiteShop}>Ouvrir la boutique du site</Button>
  {/snippet}
</EmptyState>
