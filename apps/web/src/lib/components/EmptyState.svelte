<script lang="ts">
  import type { Snippet } from 'svelte'

  let { title, children }: { title: string; children?: Snippet } = $props()
</script>

<div class="text-muted-foreground flex flex-col items-center gap-1 rounded-xl border border-dashed px-6 py-12 text-center text-balance">
  <p class="text-foreground m-0 font-medium">{title}</p>
  {#if children}<p class="m-0">{@render children()}</p>{/if}
</div>
