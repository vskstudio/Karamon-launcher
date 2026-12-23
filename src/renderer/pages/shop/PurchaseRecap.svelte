<script lang="ts">
  import type { ShopOffer } from '../../../ipc/contract';
  import { api } from '../../state/api';
  import { links } from '../../state/links';
  import { activeAccount } from '../../state/session';
  import { Button, Checkbox } from '../../ui';
  import { offerPricing } from './pricing';

  interface PurchaseRecapProps {
    offer: ShopOffer;
    cancelled: boolean;
    onpay: (playerName: string) => void;
  }

  const { offer, cancelled, onpay }: PurchaseRecapProps = $props();
  let accepted = $state(false);
  const account = $derived(activeAccount.value);
  const pricing = $derived(offerPricing(offer));
  const price = $derived(`${pricing.price}${pricing.cadence}`);

  function pay(): void {
    if (account && accepted) onpay(account.name);
  }
</script>

<div class="shop-dialog__content">
  <dl class="shop-recap surface surface--inset">
    <div class="shop-recap__row">
      <dt>Livré sur</dt>
      <dd class="shop-recap__player">{account ? account.name : 'Aucun compte connecté'}</dd>
    </div>
    <div class="shop-recap__row">
      <dt>Total</dt>
      <dd class="shop-recap__total num">{price}</dd>
    </div>
  </dl>
  <div class="shop-dialog__terms">
    <Checkbox checked={accepted} onchange={(checked) => (accepted = checked)}>
      J’accepte les conditions générales de vente. Je demande la livraison immédiate de mon achat et je renonce à mon droit de rétractation
      dès cette livraison.
    </Checkbox>
    <Button variant="ghost" size="sm" glyph="external" class="shop-dialog__terms-link" onclick={() => void api.openExternal(links.terms)}>
      Lire les conditions de vente
    </Button>
  </div>
  {#if cancelled}
    <p class="shop-dialog__notice" role="status">Paiement annulé, rien n’a été débité. Tu peux réessayer quand tu veux.</p>
  {/if}
  <Button variant="primary" size="lg" full disabled={!account || !accepted} onclick={pay}>
    {offer.kind === 'subscription' ? `S’abonner, ${price}` : `Payer ${price}`}
  </Button>
  <p class="shop-dialog__fineprint">
    Le paiement s’ouvre dans une fenêtre sécurisée Stripe. Tu peux payer par carte, Apple Pay ou Google Pay.
  </p>
</div>
