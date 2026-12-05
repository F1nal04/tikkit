<script lang="ts">
  import { messages, type Locale } from '#lib/i18n.ts'
  let { ids, locale }: { ids: string[]; locale: Locale } = $props()
  let h = $derived(messages[locale].history)
</script>
{#if ids.length}
  <ul class="images" aria-label={messages[locale].screenshots.label}>
    {#each ids as id, i (id)}
      <li class="grid content-start gap-2"><img class="bg-muted h-36 w-full object-contain" src="/api/screenshots/{id}/preview" alt="{h.screenshot} {i + 1}" loading="lazy" /><a class="text-sm" href="/api/screenshots/{id}/download">{h.download} {i + 1}</a></li>
    {/each}
  </ul>
{/if}
