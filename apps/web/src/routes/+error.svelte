<script lang="ts">
  import { page } from '$app/state'
  import ErrorView from '#lib/components/ErrorView.svelte'

  // Rendered inside the root layout, so signed-in users keep the shell around it.
  // `page.data` has no locale only if the root layout itself failed to load.
  const locale = $derived(page.data.locale ?? 'en')
</script>

<!-- The description reads muted; the way home sits below it, quiet. -->
<div class="[&>p:first-of-type]:text-muted-foreground [&>p:last-of-type]:mt-6 [&>p:last-of-type]:text-sm">
  <ErrorView status={page.status} {locale} retry={page.url.pathname + page.url.search} />
</div>
