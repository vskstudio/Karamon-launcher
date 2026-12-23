<script lang="ts">
  import pass from '../../assets/art/offer-pass.webp';
  import { navigate } from '../../state/navigation';
  import { Glyph, PanelButton } from '../../ui';

  const textId = $props.id();
</script>

<PanelButton onclick={() => navigate('shop')} class="account__shop" label="Ouvrir la boutique" describedBy={textId}>
  <img class="account__shop-art float" src={pass} alt="" width={72} height={63} />
  <span class="account__shop-text">
    <strong>Ouvrir la boutique</strong>
    <span id={textId}>Lumis et Pass Karamon</span>
  </span>
  <Glyph name="chevronRight" size={18} class="account__shop-chevron" />
</PanelButton>
