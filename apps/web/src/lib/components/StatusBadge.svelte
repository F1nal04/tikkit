<script lang="ts">
  import type { TicketStatus } from '#lib/status.ts'
  import { Badge } from '#lib/components/ui/badge/index.ts'
  import { cn } from '#lib/utils.ts'

  let { status, label }: { status: TicketStatus; label: string } = $props()
  // The dot only reinforces the text; status groups share a tone.
  const tone: Record<TicketStatus, string> = {
    draft: 'bg-muted-foreground',
    ai_processing: 'bg-info',
    awaiting_ai_decision: 'bg-warning',
    queued: 'bg-muted-foreground',
    in_progress: 'bg-info',
    waiting_for_requester: 'bg-warning',
    awaiting_confirmation: 'bg-warning',
    closed: 'bg-success',
    cancelled: 'bg-destructive',
    ai_solved: 'bg-success',
  }
</script>

<!-- The text is the indicator; colour only reinforces it. `data-status` is the stable identifier. -->
<Badge variant="outline" class="badge max-w-full gap-1.5 text-xs whitespace-normal" data-status={status}>
  <span class={cn('size-1.5 rounded-full', tone[status])} aria-hidden="true"></span>{label}
</Badge>
