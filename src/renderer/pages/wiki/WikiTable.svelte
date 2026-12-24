<script lang="ts">
  import type { WikiBlock } from '../../../ipc/contract';
  import WikiInlines from './WikiInlines.svelte';

  interface WikiTableProps {
    block: Extract<WikiBlock, { kind: 'table' }>;
  }

  const { block }: WikiTableProps = $props();
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div class="wiki-table" role="region" aria-label="Tableau" tabindex="0">
  <table>
    {#if block.head.length > 0}
      <thead>
        <tr>
          {#each block.head as cell, index (index)}
            <th scope="col"><WikiInlines items={cell} /></th>
          {/each}
        </tr>
      </thead>
    {/if}
    <tbody>
      {#each block.rows as row, rowIndex (rowIndex)}
        <tr>
          {#each row as cell, cellIndex (cellIndex)}
            <td><WikiInlines items={cell} /></td>
          {/each}
        </tr>
      {/each}
    </tbody>
  </table>
</div>
