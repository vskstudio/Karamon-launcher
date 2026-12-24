<script lang="ts">
  import { tick } from 'svelte';
  import type { ShopOffer } from '../../../ipc/contract';
  import { checkout } from '../../state/shop';
  import { Button, Dialog, Glyph, Spinner } from '../../ui';
  import OfferHero from './OfferHero.svelte';
  import { paidText, paidTitle, recapSubtitle, recapTitle } from './offerText';
  import PurchaseRecap from './PurchaseRecap.svelte';

  type Step =
    { kind: 'recap'; cancelled: boolean } | { kind: 'waiting' } | { kind: 'paid'; playerName: string } | { kind: 'error'; message: string };

  interface PurchaseDialogProps {
    offer: ShopOffer;
    onclose: () => void;
  }

  const { offer, onclose }: PurchaseDialogProps = $props();
  let step = $state.raw<Step>({ kind: 'recap', cancelled: false });
  let content = $state<HTMLElement | null>(null);

  const title = $derived.by(() => {
    if (step.kind === 'waiting') return 'Termine le paiement';
    if (step.kind === 'paid') return paidTitle(offer);
    if (step.kind === 'error') return 'Paiement impossible';
    return recapTitle(offer);
  });
  const description = $derived(step.kind === 'recap' ? recapSubtitle(offer) : '');
  const footer = $derived(step.kind === 'paid' ? paidFooter : step.kind === 'error' ? errorFooter : undefined);

  async function goTo(next: Step): Promise<void> {
    step = next;
    await tick();
    content?.closest<HTMLElement>('[role="dialog"]')?.focus();
  }

  async function pay(playerName: string): Promise<void> {
    void goTo({ kind: 'waiting' });
    const result = await checkout(offer, playerName);
    if (result.status === 'paid') await goTo({ kind: 'paid', playerName });
    else if (result.status === 'cancelled') await goTo({ kind: 'recap', cancelled: true });
    else await goTo({ kind: 'error', message: result.error });
  }
</script>

{#snippet hero()}<OfferHero {offer} />{/snippet}

{#snippet paidFooter()}
  <Button variant="primary" full onclick={onclose}>Génial</Button>
{/snippet}

{#snippet errorFooter()}
  <Button variant="ghost" onclick={onclose}>Fermer</Button>
  <Button variant="primary" glyph="refresh" onclick={() => void goTo({ kind: 'recap', cancelled: false })}>Réessayer</Button>
{/snippet}

<Dialog open {onclose} {title} {description} {hero} {footer} dismissible={step.kind !== 'waiting'}>
  <div class="shop-dialog__step" bind:this={content}>
    {#if step.kind === 'waiting'}
      <div class="shop-dialog__center">
        <Spinner size={32} label="Paiement en cours" />
        <p class="shop-dialog__text">Termine le paiement dans la fenêtre sécurisée. Le launcher attend la confirmation de Stripe.</p>
      </div>
    {:else if step.kind === 'paid'}
      <div class="shop-dialog__center">
        <span class="shop-dialog__success" aria-hidden="true"><Glyph name="check" size={24} strokeWidth={3} /></span>
        <p class="shop-dialog__text" role="status">{paidText(offer, step.playerName)}</p>
      </div>
    {:else if step.kind === 'error'}
      <div class="shop-dialog__error" role="alert">
        <Glyph name="warning" size={16} />
        <span>{step.message || 'Le paiement n’a pas pu aboutir. Rien n’a été débité.'}</span>
      </div>
    {:else}
      <PurchaseRecap {offer} cancelled={step.cancelled} onpay={(playerName) => void pay(playerName)} />
    {/if}
  </div>
</Dialog>
