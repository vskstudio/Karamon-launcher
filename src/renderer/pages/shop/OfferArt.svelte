<script lang="ts">
  interface OfferArtProps {
    src: string;
    fallback: string;
    class?: string;
  }

  const { src, fallback, class: className }: OfferArtProps = $props();
  let failed = $state(false);
</script>

<img class={className} src={src && !failed ? src : fallback} alt="" loading="lazy" draggable="false" onerror={() => (failed = true)} />
