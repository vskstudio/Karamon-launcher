<script lang="ts">
  interface Step {
    title: string;
    text: string;
  }

  const steps: readonly Step[] = [
    { title: 'Choisis ton pack', text: 'Ton compte connecté est déjà rempli, pas de pseudo à retaper.' },
    { title: 'Paie en sécurité', text: 'Par Stripe, en carte, Apple Pay ou Google Pay. Le launcher ne voit jamais ta carte.' },
    { title: 'Joue', text: 'Les Lumis arrivent en jeu en quelques secondes, même si tu es connecté.' },
  ];
</script>

<ol class="shop__steps" aria-label="Comment ça marche">
  {#each steps as step, index (step.title)}
    <li class="shop__step surface">
      <span class="shop__step-index num" aria-hidden="true">{index + 1}</span>
      <span class="shop__step-text">
        <strong>{step.title}</strong>
        <span>{step.text}</span>
      </span>
    </li>
  {/each}
</ol>
