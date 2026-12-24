<script lang="ts">
  import { packInfo } from '../../state/content';
  import { Panel, Stat } from '../../ui';
  import { formatNumber, formatSize } from '../../util/format';
  import type { ModsState } from './modsState';

  interface PackStatsProps {
    mods: ModsState;
  }

  const { mods }: PackStatsProps = $props();
  const info = $derived(packInfo.value);
  const list = $derived(mods.status === 'ready' ? mods.data.mods : null);
  const disabled = $derived(list?.filter((mod) => mod.disabled).length ?? null);
  const total = $derived(list?.reduce((sum, mod) => sum + mod.size, 0) ?? null);
</script>

<div class="pack__stats">
  <Panel padding="lg">
    <Stat
      label="Version du pack"
      value={info?.version ?? '…'}
      hint={info?.upToDate === true ? 'À jour' : info?.upToDate === false ? 'Mise à jour disponible' : undefined}
      tone={info?.upToDate === false ? 'warning' : 'success'}
    />
  </Panel>
  <Panel padding="lg">
    <Stat label="Mods" value={list ? formatNumber(list.length) : '…'} hint={info ? `Minecraft ${info.minecraft}` : undefined} />
  </Panel>
  <Panel padding="lg">
    <Stat label="Désactivés" value={disabled === null ? '…' : formatNumber(disabled)} hint="Par tes réglages graphiques" />
  </Panel>
  <Panel padding="lg">
    <Stat label="Taille" value={total === null ? '…' : formatSize(total)} hint="Mods installés" />
  </Panel>
</div>
