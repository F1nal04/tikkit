<script lang="ts">
  import CircleAlertIcon from '@lucide/svelte/icons/circle-alert'
  import type { SummaryItem } from '#lib/a11y.ts'
  import { Alert } from '#lib/components/ui/alert/index.ts'

  let { title, items = [] }: { title: string; items?: SummaryItem[] } = $props()
</script>

<!-- Focus moves here after a failed submit, so this is not also an alert (that would announce twice). -->
<Alert variant="destructive" class="border-destructive/40 my-4" role={null} id="form-errors" tabindex={-1}>
  <CircleAlertIcon aria-hidden="true" />
  <div class="col-start-2">
    <p class="m-0 font-medium">{title}</p>
    {#if items.length}
      <ul class="mt-1 mb-0">
        {#each items as item (item.id)}
          <li><a class="inline-block py-0.5" href="#{item.id}">{item.label}: {item.text}</a></li>
        {/each}
      </ul>
    {/if}
  </div>
</Alert>
