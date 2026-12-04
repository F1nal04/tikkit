<script lang="ts">
  import { invalidateAll } from '$app/navigation'
  import { ApiError, type Schemas } from '@tikkit/api-client'
  import { aiStep, aiStepPolls, AI_POLL_MS } from '#lib/aiStep.ts'
  import { api } from '#lib/api.ts'
  import Alert from '#lib/components/Alert.svelte'
  import ErrorSummary from '#lib/components/ErrorSummary.svelte'
  import Field from '#lib/components/Field.svelte'
  import StatusBadge from '#lib/components/StatusBadge.svelte'
  import ScreenshotGallery from '#lib/ScreenshotGallery.svelte'
  import ScreenshotPicker from '#lib/ScreenshotPicker.svelte'
  import { fieldItems, focusFormErrors } from '#lib/a11y.ts'
  import { messages, errorText, fieldText } from '#lib/i18n.ts'
  import { attemptFor, type Attempt } from '#lib/intake.ts'
  import { poll } from '#lib/poll.ts'
  import { requesterActions, publicText, isAiStage } from '#lib/requester.ts'
  import AiStep from './AiStep.svelte'
  import type { PageProps } from './$types'

  let { data }: PageProps = $props()
  let t = $derived(messages[data.locale])
  let h = $derived(t.history)
  let ticket = $derived(data.ticket)
  let actions = $derived(ticket && data.policy ? requesterActions(ticket, data.policy) : null)
  let proposal = $derived(ticket?.transitions.findLast((e) => e.event_type === 'propose_resolution'))
  let body = $state('')
  let screenshots = $state<string[]>([])
  let uploading = $state(false)
  let reason = $state('')
  let cancelling = $state(false)
  let busy = $state(false)
  let deciding = $state(false)
  let failure = $state<unknown>(null)
  let fields = $state<Record<string, string[]>>({})
  let feedback = $state<'reply' | 'action' | null>(null)
  let changed = $state(false)
  let attempt: Attempt | null = null
  let activeTicketId: string | undefined
  $effect(() => {
    const id = data.ticket?.id
    if (id && id !== activeTicketId) {
      activeTicketId = id
      body = ''; screenshots = []; reason = ''; cancelling = false
      failure = null; fields = {}; feedback = null; changed = false; attempt = null
    }
  })
  let more = $state<Schemas['Message'][]>([])
  let moreCursor = $state<string | null | undefined>(undefined)
  let loadingMore = $state(false)
  let messagesPage = $derived([...(data.conversation?.items ?? []), ...more])
  let cursor = $derived(moreCursor === undefined ? data.conversation?.next_cursor : moreCursor)
  // A refresh restarts conversation pagination; it does not discard unsent form input.
  $effect(() => { data.conversation; more = []; moreCursor = undefined })

  // The AI step moves on without the requester (suggestion ready, automatic handoff, another tab),
  // so the page follows the server while that step is undecided and stops once it is settled.
  // An unavailable reload keeps the timer it had, so a short outage does not strand the wait.
  let watched = false
  $effect.pre(() => { if (ticket) watched = aiStepPolls(aiStep(ticket).kind) })
  let polling = $derived(ticket ? aiStepPolls(aiStep(ticket).kind) : data.unavailable && watched)
  $effect(() => {
    if (!polling) return
    return poll(async (current) => {
      if (!current() || busy || deciding) return
      if (!data.ticket || !data.activity) return refresh()
      let version: string
      try {
        ;({ version } = await api(data.locale).request('get', '/api/tickets/{id}/activity', { path: { id: data.ticket.id } }))
      } catch (e) {
        if (!current()) return
        // Signed out or no longer visible: the reload turns the page into that answer.
        if (e instanceof ApiError && e.status >= 400 && e.status < 500) return refresh()
        throw e
      }
      if (!current() || busy || deciding || version === data.activity.version) return
      await refresh()
    }, AI_POLL_MS)
  })

  const when = (iso: string) => new Date(iso).toLocaleString(data.locale, { timeZone: 'UTC', timeZoneName: 'short' })
  function start() { failure = null; fields = {}; feedback = null; changed = false }
  async function refresh() {
    try { await invalidateAll() } catch (e) { failure = e }
  }
  async function failed(e: unknown) {
    failure = e
    if (e instanceof ApiError) {
      fields = e.fields
      if (e.status === 403 || e.status === 409) { changed = true; await refresh() }
    }
  }
  async function act(action: Schemas['RequesterAction']) {
    if (busy || deciding || !ticket) return
    start(); busy = true
    let errored = false
    try {
      await api(data.locale).request('post', '/api/tickets/{id}/actions', { path: { id: ticket.id }, body: action })
      feedback = 'action'; cancelling = false; reason = ''
      await refresh()
    } catch (e) { errored = true; await failed(e) } finally { busy = false }
    // After the buttons work again, so a retry is not swallowed by the in-flight guard.
    if (errored) await focusFormErrors()
  }
  async function send() {
    if (busy || uploading || !ticket || !actions?.reply) return
    start()
    if (!body.trim()) { fields = { body: ['required'] }; await focusFormErrors(); return }
    if ([...body].length > 10000) { fields = { body: ['too_long'] }; await focusFormErrors(); return }
    busy = true
    const input = { body, screenshot_ids: screenshots }
    attempt = attemptFor(attempt, JSON.stringify({ ticket: ticket.id, ...input }))
    let errored = false
    try {
      await api(data.locale).request('post', '/api/tickets/{id}/replies', {
        path: { id: ticket.id }, body: { ...input, idempotency_key: attempt.key },
      })
      body = ''; screenshots = []; attempt = null; feedback = 'reply'
      await refresh()
    } catch (e) { errored = true; await failed(e) } finally { busy = false }
    if (errored) await focusFormErrors()
  }
  async function loadMore() {
    if (loadingMore || !cursor || !ticket) return
    loadingMore = true; failure = null
    try {
      const page = await api(data.locale).request('get', '/api/tickets/{id}/messages', { path: { id: ticket.id }, query: { cursor, limit: 25 } })
      more = [...more, ...page.items]; moreCursor = page.next_cursor
    } catch (e) { failure = e } finally { loadingMore = false }
  }
</script>

<svelte:head><title>{ticket ? `#${ticket.reference} · ${ticket.subject}` : t.myTicketsTitle}</title></svelte:head>
<p class="mt-0 text-sm"><a href="/">{h.back}</a></p>
{#if data.unavailable || !ticket}
  <h1>{h.detail}</h1>
  <Alert>{errorText(t, { code: 'unavailable' })}</Alert>
  <button onclick={refresh}>{h.refresh}</button>
{:else}
  <div class="flex flex-wrap items-end justify-between gap-4">
    <h1 class="min-w-0">#{ticket.reference} · {ticket.subject}</h1>
    <button class="secondary" onclick={refresh} disabled={busy || deciding}>{h.refresh}</button>
  </div>
  {#if ticket.content_removed_at}<Alert kind="info">{t.retention.contentRemoved}</Alert>{:else if ticket.ai?.content_removed}<Alert kind="info">{t.retention.aiContentRemoved}</Alert>{/if}
  {#if feedback}<Alert kind="success">{feedback === 'reply' ? h.replySent : h.actionSaved}</Alert>{/if}
  {#if changed}<ErrorSummary title={h.changed} />
  {:else if failure || Object.keys(fields).length}
    <ErrorSummary
      title={Object.keys(fields).length && !failure ? t.errors.validation_failed : errorText(t, failure)}
      items={fieldItems(fields, { reason: h.reason, body: h.message }, (code) => fieldText(t, code))}
    />
  {/if}

  <div class="mt-6 grid gap-6 lg:grid-cols-[minmax(0,1fr)_20rem] lg:items-start lg:gap-8">
    <div class="grid gap-6 lg:col-start-2 lg:row-start-1">
      <div class="bg-card rounded-xl border p-5 shadow-xs">
        <p class="mt-0 mb-4"><StatusBadge status={ticket.status} label={t.ticketStatuses[ticket.status]} /></p>
        <dl class="facts my-0 border-t pt-4">
          <div><dt>{h.team}</dt><dd>{ticket.assignment.team_name ?? (isAiStage(ticket.status) ? h.noHumanTeam : h.generalQueue)}</dd></div>
          <div><dt>{h.assignee}</dt><dd>{ticket.assignment.assignee_display_name ?? h.unassigned}</dd></div>
          <div><dt>{h.priority}</dt><dd>{ticket.priority_name}</dd></div>
          <div><dt>{h.created}</dt><dd><time datetime={ticket.created_at}>{when(ticket.created_at)}</time></dd></div>
        </dl>
        {#if ticket.closure_reason}<p class="text-muted-foreground mb-0 border-t pt-3">{t.closureReasons[ticket.closure_reason]}</p>{/if}
      </div>
      {#if actions?.reopen || actions?.cancel || cancelling}
        <div class="bg-card grid gap-4 rounded-xl border p-5 shadow-xs">
          {#if actions?.reopen}<p class="my-0"><button class="w-full" disabled={busy} onclick={() => act({ action: 'reopen' })}>{h.reopen}</button></p>{/if}
          {#if actions?.cancel}<p class="my-0"><button class="secondary w-full" disabled={busy || deciding} aria-expanded={cancelling} onclick={() => (cancelling = !cancelling)}>{h.cancel}</button></p>{/if}
          {#if cancelling}
            <form aria-label={h.cancel} onsubmit={(e) => { e.preventDefault(); act({ action: 'cancel', reason }) }} novalidate>
              <Field name="reason" label={h.reason} hint={h.reasonHint} multiline required bind:value={reason} error={fieldText(t, fields.reason?.[0])} />
              <div class="actions"><button disabled={busy || deciding || !actions?.cancel}>{h.confirmCancel}</button><button type="button" class="secondary" disabled={busy} onclick={() => (cancelling = false)}>{h.keep}</button></div>
            </form>
          {/if}
        </div>
      {/if}
    </div>

    <div class="grid min-w-0 gap-6 lg:col-start-1 lg:row-start-1">
      <AiStep {ticket} policy={data.aiPolicy} locale={data.locale} disabled={busy} bind:busy={deciding} />

      {#if actions?.resolution}
        <section class="bg-card rounded-xl border p-5 shadow-xs sm:p-6" aria-labelledby="resolution-title">
          <h2 class="mt-0" id="resolution-title">{h.resolution}</h2>
          {#if proposal}<p class="prose">{publicText(proposal.payload, 'summary')}</p>{/if}
          {#if ticket.confirmation_deadline}<p>{h.deadline} <time datetime={ticket.confirmation_deadline}>{when(ticket.confirmation_deadline)}</time></p>{/if}
          <p class="hint">{h.timeoutHint}</p>
          <div class="actions mt-4">
            <button disabled={busy} onclick={() => act({ action: 'accept_resolution', proposal_version: ticket!.proposal_version })}>{h.confirm}</button>
            <button class="secondary" disabled={busy} onclick={() => act({ action: 'reject_resolution', proposal_version: ticket!.proposal_version })}>{h.reject}</button>
          </div>
        </section>
      {/if}

      <section class="bg-card rounded-xl border p-5 shadow-xs sm:p-6" aria-labelledby="intake-title">
        <h2 class="mt-0" id="intake-title">{h.intake}</h2>
        <p class="hint">{h.frozen}</p>
        <dl class="facts">
          <div><dt>{h.category}</dt><dd>{ticket.intake_snapshot?.catalog.category_name ?? ticket.category_name}</dd></div>
          <div><dt>{h.originalPriority}</dt><dd>{ticket.intake_snapshot?.catalog.priority_name ?? ticket.priority_name}</dd></div>
          {#each ticket.intake_snapshot?.catalog.answers ?? [] as answer (answer.field_id)}<div><dt>{answer.label}</dt><dd class="prose">{answer.value}</dd></div>{/each}
        </dl>
        <p class="prose mt-4">{ticket.intake_snapshot?.description ?? ticket.description}</p>
        <ScreenshotGallery ids={ticket.intake_snapshot?.screenshot_ids ?? []} locale={data.locale} />
        {#if ticket.removed_screenshots > 0}<p class="hint" data-testid="screenshots-removed">{t.retention.screenshotsRemoved.replace('{count}', String(ticket.removed_screenshots))}</p>{/if}
      </section>

      <section class="bg-card rounded-xl border p-5 shadow-xs sm:p-6" aria-labelledby="conversation-title">
        <h2 class="mt-0" id="conversation-title">{h.conversation}</h2>
        {#if !messagesPage.length}<p class="text-muted-foreground">{h.noMessages}</p>{/if}
        <ol class="timeline">
          {#each messagesPage as message (message.id)}
            <li><article><h3 class="[overflow-wrap:anywhere]">{message.author_display_name} · {message.author_kind === 'requester' ? h.requester : h.staff}</h3><time class="meta" datetime={message.created_at}>{when(message.created_at)}</time><p class="prose">{message.body}</p><ScreenshotGallery ids={message.screenshot_ids} locale={data.locale} /></article></li>
          {/each}
        </ol>
        {#if cursor}<button class="secondary" disabled={loadingMore} onclick={loadMore}>{h.moreMessages}</button>{/if}
        {#if actions?.reply || body || screenshots.length}
          <div class="mt-6 border-t pt-6">
            {#if !actions?.reply}<p class="hint mt-0">{h.unsentClosed}</p>{/if}
            <form aria-label={h.reply} onsubmit={(e) => { e.preventDefault(); send() }} novalidate>
              <fieldset class="grid gap-4 border-0 p-0" disabled={busy || !actions?.reply}>
                <legend class="mb-4 px-0 text-base font-semibold">{h.reply}</legend>
                <Field name="body" label={h.message} hint={h.appendOnly} multiline required bind:value={body} error={fieldText(t, fields.body?.[0])} />
                <ScreenshotPicker locale={data.locale} bind:ids={screenshots} bind:uploading disabled={busy} />
                {#if fields.screenshot_ids}<p class="error" role="alert">{fieldText(t, fields.screenshot_ids[0])}</p>{/if}
                <div class="actions"><button disabled={busy || uploading || !actions?.reply}>{h.send}</button></div>
              </fieldset>
            </form>
          </div>
        {/if}
      </section>

      <section class="bg-card rounded-xl border p-5 shadow-xs sm:p-6" aria-labelledby="history-title">
        <h2 class="mt-0" id="history-title">{h.transitions}</h2>
        <ol class="timeline mb-0 [&>li:last-child]:pb-0">
          {#each ticket.transitions as event (event.id)}
            <li>
              <p><strong class="font-medium">{h.events[event.event_type as keyof typeof h.events] ?? t.ticketStatuses[event.to_status]}</strong> · {t.ticketStatuses[event.to_status]}</p>
              <time class="meta" datetime={event.created_at}>{when(event.created_at)}</time>
              {#if publicText(event.payload, 'summary')}<p class="prose">{publicText(event.payload, 'summary')}</p>{/if}
              {#if publicText(event.payload, 'reason')}<p class="prose">{h.reason}: {publicText(event.payload, 'reason')}</p>{/if}
            </li>
          {/each}
        </ol>
      </section>
    </div>
  </div>
{/if}
