<script lang="ts">
  import { Page, PageHeader } from '../../ui';
  import BackupsPanel from './BackupsPanel.svelte';
  import CrashesPanel from './CrashesPanel.svelte';
  import DiagnosticCard from './DiagnosticCard.svelte';
  import JavaCard from './JavaCard.svelte';
  import MemoryCard from './MemoryCard.svelte';
  import './tools.css';
</script>

<Page label="Outils" class="tools">
  <PageHeader
    eyebrow="Installation"
    title="Outils"
    description="Java, sauvegardes, crashs. Tout ce qu’il faut pour régler un souci sans ouvrir de ticket."
  />
  <div class="tools__cards">
    <JavaCard />
    <MemoryCard />
    <DiagnosticCard />
  </div>
  <div class="tools__columns">
    <CrashesPanel />
    <BackupsPanel />
  </div>
</Page>
