<script lang="ts">
  let { label }: { label: string } = $props()
</script>

<p class="bg-popover fixed end-4 top-3 z-50 m-0 flex items-center gap-2 rounded-md border px-3 py-1.5 text-sm shadow-sm" role="status">
  <span class="border-border border-t-foreground inline-block size-4 animate-spin rounded-full border-2" aria-hidden="true"></span>{label}
</p>
