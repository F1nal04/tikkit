<script lang="ts">
  import type { Snippet } from 'svelte'
  import CircleAlertIcon from '@lucide/svelte/icons/circle-alert'
  import CircleCheckIcon from '@lucide/svelte/icons/circle-check'
  import InfoIcon from '@lucide/svelte/icons/info'
  import { Alert } from '#lib/components/ui/alert/index.ts'
  import { cn } from '#lib/utils.ts'

  let {
  kind = 'error',
  /** A form-error summary: focusable, so a failed submit can move focus here. */
  summary = false,
  children,
}: { kind?: 'error' | 'info' | 'success'; summary?: boolean; children: Snippet } = $props()
  const Icon = $derived(kind === 'error' ? CircleAlertIcon : kind === 'success' ? CircleCheckIcon : InfoIcon)
</script>

<!-- The icon is decorative, so the text stays the accessible name and colour is never the only cue. -->
<Alert
  variant={kind === 'error' ? 'destructive' : 'default'}
  class={cn('my-4 [&_a]:font-medium', kind === 'error' && 'border-destructive/40', kind === 'success' && 'border-success/40 [&>svg]:text-success')}
  role={kind === 'error' ? 'alert' : 'status'}
  id={summary ? 'form-errors' : undefined}
  tabindex={summary ? -1 : undefined}
><Icon aria-hidden="true" /><div class="col-start-2 [&>p]:my-1">{@render children()}</div></Alert>
