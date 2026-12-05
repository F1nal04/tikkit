<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon from './Icon.svelte'
  import { Alert } from '#lib/components/ui/alert/index.ts'
  import { cn } from '#lib/utils.ts'

  let {
  kind = 'error',
  /** A form-error summary: focusable, so a failed submit can move focus here. */
  summary = false,
  children,
}: { kind?: 'error' | 'info' | 'success'; summary?: boolean; children: Snippet } = $props()
</script>

<!-- The icon is decorative, so the text stays the accessible name and colour is never the only cue. -->
<Alert
  variant={kind === 'error' ? 'destructive' : 'default'}
  class={cn('my-4 [&_a]:font-medium', kind === 'error' && 'border-destructive/40', kind === 'success' && 'border-success/40 [&>svg]:text-success')}
  role={kind === 'error' ? 'alert' : 'status'}
  id={summary ? 'form-errors' : undefined}
  tabindex={summary ? -1 : undefined}
><Icon name={kind === 'error' ? 'circle-alert' : kind === 'success' ? 'circle-check' : 'info'} /><div class="col-start-2 [&>p]:my-1">{@render children()}</div></Alert>
