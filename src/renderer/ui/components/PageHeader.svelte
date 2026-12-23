<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { Content as HeaderContent } from '../content';
  import Content from './Content.svelte';
  import './Layout.css';

  interface PageHeaderProps {
    eyebrow?: string;
    title: string;
    description?: HeaderContent;
    actions?: Snippet;
  }

  const { eyebrow, title, description, actions }: PageHeaderProps = $props();
</script>

<header class="ui-page-header">
  <div class="ui-page-header__text">
    {#if eyebrow}<p class="ui-eyebrow">{eyebrow}</p>{/if}
    <h1 class="ui-page-header__title">{title}</h1>
    {#if description}<p class="ui-page-header__description"><Content content={description} /></p>{/if}
  </div>
  {#if actions}<div class="ui-page-header__actions">{@render actions()}</div>{/if}
</header>
