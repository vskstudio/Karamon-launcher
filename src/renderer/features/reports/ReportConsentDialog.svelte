<script lang="ts">
  import { consentRequests } from '../../state/notices';
  import ConsentRequestDialog from './ConsentRequestDialog.svelte';
</script>

{#each consentRequests.value.slice(0, 1) as request (request.reportId)}
  <ConsentRequestDialog {request} />
{/each}
