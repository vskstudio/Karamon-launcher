<script lang="ts">
  const PACKS = 6;
</script>

<div class="shop__loading" aria-busy="true" aria-label="Chargement de la boutique">
  <div class="shop__skeleton shop__skeleton--pass"></div>
  <div class="shop__packs">
    {#each { length: PACKS }, index (index)}
      <div class="shop__skeleton shop__skeleton--pack"></div>
    {/each}
  </div>
</div>
