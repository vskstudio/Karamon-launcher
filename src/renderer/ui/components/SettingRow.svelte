<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { Content as RowContent } from '../content';
  import Content from './Content.svelte';
  import './Layout.css';

  interface SettingRowProps {
    title: string;
    description?: RowContent | undefined;
    control: Snippet<[{ labelId: string; descriptionId: string }]>;
  }

  const { title, description, control }: SettingRowProps = $props();
  const id = $props.id();
  const labelId = `${id}-label`;
  const descriptionId = `${id}-description`;
</script>

<div class="ui-setting">
  <div class="ui-setting__text">
    <div id={labelId} class="ui-setting__title">{title}</div>
    {#if description}
      <div id={descriptionId} class="ui-setting__description"><Content content={description} /></div>
    {/if}
  </div>
  <div class="ui-setting__control">{@render control({ labelId, descriptionId })}</div>
</div>
