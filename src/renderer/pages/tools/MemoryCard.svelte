<script lang="ts">
  import { config, system } from '../../state/config';
  import { formatGo, MIN_COMFORTABLE_MEMORY_MB, startupMemoryMb } from '../../state/memory';
  import { navigate } from '../../state/navigation';
  import { Button, Panel, Stat } from '../../ui';

  const settings = $derived(config.value);
  const machine = $derived(system.value);
  const effective = $derived(settings ? startupMemoryMb(settings, machine) : 0);
  const capped = $derived(settings !== null && effective < settings.memoryMb);
  const low = $derived(effective < MIN_COMFORTABLE_MEMORY_MB);
  const total = $derived(machine ? ` sur ${formatGo(machine.totalMemMb, 0)}` : '');
  const hint = $derived.by(() => {
    if (low && capped) return 'Limitée par les graphismes Léger, le pack risque de manquer de mémoire.';
    if (low) return 'Trop peu, le pack risque de manquer de mémoire.';
    if (capped) return 'Limitée par les graphismes Léger.';
    return 'Confortable pour le pack.';
  });
</script>

<Panel padding="lg" class="tools__card">
  {#if settings}
    <Stat label="Mémoire" value="{formatGo(effective)}{total}" {hint} tone={low ? 'warning' : 'success'} />
    <div class="tools__card-actions">
      <Button size="sm" variant={low ? 'primary' : 'secondary'} onclick={() => navigate('settings', 'memory')}>Ajuster</Button>
    </div>
  {:else}
    <Stat label="Mémoire" value="…" />
  {/if}
</Panel>
