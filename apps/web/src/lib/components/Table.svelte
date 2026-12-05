<script lang="ts">
  import type { Snippet } from 'svelte'
  import EmptyState from './EmptyState.svelte'

  type Props = { caption: string; empty: string; isEmpty: boolean; head: Snippet; children: Snippet }
  let { caption, empty, isEmpty, head, children }: Props = $props()
</script>

{#if isEmpty}
  <EmptyState title={empty} />
{:else}
  <!-- A scrollable region must be focusable so keyboard users can reach wide tables on small screens. -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div class="bg-card max-w-full overflow-x-auto rounded-xl border shadow-xs [&_tbody_tr:hover]:bg-muted/50" role="region" aria-label={caption} tabindex="0">
    <table class="[&_tr>*:first-child]:ps-4 [&_tr>*:last-child]:pe-4">
      <caption class="sr-only">{caption}</caption>
      <thead class="[&_th]:text-muted-foreground">{@render head()}</thead>
      <tbody>{@render children()}</tbody>
    </table>
  </div>
{/if}
