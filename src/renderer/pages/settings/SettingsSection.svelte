<script lang="ts">
  import type { Snippet } from 'svelte';
  import { Panel } from '../../ui';
  import { sectionAnchor } from './sectionAnchor';

  interface SettingsSectionProps {
    id: string;
    title: string;
    children: Snippet;
  }

  const { id, title, children }: SettingsSectionProps = $props();
</script>

<div id={sectionAnchor(id)} class="settings__anchor">
  <Panel padding="lg" {title}>
    <div class="settings__fields">{@render children()}</div>
  </Panel>
</div>
