<script lang="ts">
  import { api } from '../../state/api';
  import { system } from '../../state/config';
  import { pendingUpdate } from '../../state/notices';
  import { Button, cx, Panel, SettingRow } from '../../ui';
  import { NOTHING_CHECKED, viewOfCheck, viewOfFailure } from './updateView';

  const statusId = $props.id();
  let checked = $state.raw(NOTHING_CHECKED);
  let checking = $state(false);
  const info = $derived(system.value);
  const ready = $derived(pendingUpdate.value);
  const view = $derived(
    ready ? viewOfCheck({ status: ready.install === 'download' ? 'available' : 'downloaded', version: ready.version }) : checked,
  );

  async function check(): Promise<void> {
    checking = true;
    try {
      checked = viewOfCheck(await api.checkForUpdate());
    } catch (error) {
      checked = viewOfFailure(error);
    } finally {
      checking = false;
    }
  }
</script>

<Panel padding="lg" title="Version">
  <SettingRow title={info ? `Launcher ${info.appVersion}` : 'Launcher'}>
    {#snippet description()}
      <span id={statusId} class={cx('settings__update', `settings__update--${view.tone}`)} role="status">{view.text}</span>
    {/snippet}
    {#snippet control()}
      {#if view.installLabel}
        <Button variant="primary" describedBy={statusId} onclick={() => api.installUpdate()}>{view.installLabel}</Button>
      {:else}
        <Button glyph="refresh" loading={checking} describedBy={statusId} onclick={() => void check()}>Vérifier les mises à jour</Button>
      {/if}
    {/snippet}
  </SettingRow>
</Panel>
