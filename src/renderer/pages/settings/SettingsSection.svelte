<script lang="ts">
  import type { Snippet } from 'svelte';
  import { Panel } from '../../ui';
  import { sectionAnchor } from './sectionAnchor';

  interface SettingsSectionProps {
    id: string;
    title: string;
    children: Snippet;
    actions?: Snippet;
  }

  const { id, title, children, actions }: SettingsSectionProps = $props();
</script>

<div id={sectionAnchor(id)} class="settings__anchor">
  <Panel padding="lg" {title} {actions}>
    <div class="settings__fields">{@render children()}</div>
  </Panel>
</div>
