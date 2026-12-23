<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '../../state/api';
  import { config } from '../../state/config';
  import { navigate } from '../../state/navigation';
  import { Button, Panel, Stat } from '../../ui';
  import { javaSummary, type JavaSearch } from './javaSummary';

  let search = $state.raw<JavaSearch>({ status: 'loading' });
  const summary = $derived(javaSummary(search, config.value?.javaPath ?? ''));

  async function searchJava(): Promise<void> {
    try {
      search = { status: 'ready', candidates: await api.listJava() };
    } catch {
      search = { status: 'error' };
    }
  }

  onMount(() => void searchJava());
</script>

<Panel padding="lg" class="tools__card">
  <Stat label="Java" {...summary} />
  <div class="tools__card-actions">
    <Button size="sm" onclick={() => navigate('settings', 'java')}>Changer</Button>
  </div>
</Panel>
