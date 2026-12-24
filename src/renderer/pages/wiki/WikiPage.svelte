<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { location } from '../../state/navigation';
  import { loadWikiIndex, loadWikiPage, wikiPages } from '../../state/wiki';
  import { Page } from '../../ui';
  import WikiIndexView from './WikiIndexView.svelte';
  import { headingDomId, parseWikiParam } from './wikiLinks';
  import WikiNav from './WikiNav.svelte';
  import WikiPageView from './WikiPageView.svelte';
  import './wiki.css';

  interface WikiPageProps {
    param: string | null;
  }

  const { param }: WikiPageProps = $props();
  let scroller: HTMLDivElement;
  const target = $derived(parseWikiParam(param));
  const slug = $derived(target.slug);
  const anchor = $derived(target.anchor);
  const ready = $derived(slug !== null && wikiPages.value[slug]?.status === 'ready');
  const visit = $derived({ location: location.value, ready, anchor });

  onMount(() => void loadWikiIndex());

  $effect(() => {
    const wanted = slug;
    if (wanted) untrack(() => void loadWikiPage(wanted));
  });

  $effect(() => {
    const heading = visit.ready && visit.anchor ? document.getElementById(headingDomId(visit.anchor)) : null;
    if (heading && scroller.contains(heading)) heading.scrollIntoView({ block: 'start' });
    else scroller.scrollTop = 0;
  });
</script>

<Page label="Wiki" scroll={false} padded={false} class="wiki">
  <div class="wiki__layout">
    <WikiNav activeSlug={slug} />
    <div bind:this={scroller} class="wiki__scroller">
      {#if slug}<WikiPageView {slug} />{:else}<WikiIndexView />{/if}
    </div>
  </div>
</Page>
