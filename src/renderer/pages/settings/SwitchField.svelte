<script lang="ts">
  import { editSetting, type BooleanSettingKey, type SettingsDraft } from '../../state/settings';
  import { SettingRow, Switch, type Content } from '../../ui';

  interface SwitchFieldProps {
    draft: SettingsDraft;
    key: BooleanSettingKey;
    title: string;
    description: Content;
  }

  const { draft, key, title, description }: SwitchFieldProps = $props();
</script>

<div class="settings__block settings__block--row">
  <SettingRow {title} {description}>
    {#snippet control({ descriptionId })}
      <Switch checked={draft[key]} onchange={(checked) => editSetting(key, checked)} label={title} describedBy={descriptionId} />
    {/snippet}
  </SettingRow>
</div>
