<script lang="ts">
  import { system } from '../../state/config';
  import { formatGo } from '../../state/memory';
  import { Panel, Stat } from '../../ui';
  import { formatNumber } from '../../util/format';

  const platformNames: Readonly<Record<string, string>> = { win32: 'Windows', darwin: 'macOS', linux: 'Linux' };

  const info = $derived(system.value);
</script>

{#snippet platform()}
  {#if info}<span title="{info.platform} {info.arch}">{platformNames[info.platform] ?? info.platform}</span>{:else}…{/if}
{/snippet}

<Panel padding="lg" title="Ce PC">
  <div class="settings__stats">
    <Stat label="RAM" value={info ? formatGo(info.totalMemMb, 0) : '…'} />
    <Stat label="Processeur" value={info ? `${formatNumber(info.cpuCount)} threads` : '…'} />
    <Stat label="Système" value={platform} />
  </div>
</Panel>
