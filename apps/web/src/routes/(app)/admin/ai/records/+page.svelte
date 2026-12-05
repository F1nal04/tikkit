<script lang="ts">
  import StatusBadge from '#lib/components/StatusBadge.svelte'
  import Table from '#lib/components/Table.svelte'
  import { messages } from '#lib/i18n.ts'
  import type { PageProps } from './$types'

  let { data }: PageProps = $props()
  let t = $derived(messages[data.locale])
  let r = $derived(t.ai.records)
  let stats = $derived(data.stats)
  const number = $derived(new Intl.NumberFormat(data.locale))
  const date = $derived(new Intl.DateTimeFormat(data.locale, { dateStyle: 'medium', timeStyle: 'short', timeZone: 'UTC' }))
  const when = (value: string) => `${date.format(new Date(value))} UTC`
  // Attempt codes first, then the provider and budget codes of the usage report; unknown codes show as they are.
  const codeLabel = (code: string) => {
    const labels: Record<string, string> = { ...t.ai.usage.outcomeLabels, ...r.codes }
    return labels[code] ?? code
  }
  const href = (outcome: string, cursor = '') => {
    const query = new URLSearchParams()
    if (outcome) query.set('outcome', outcome)
    if (cursor) query.set('cursor', cursor)
    const text = query.toString()
    return text ? `/admin/ai/records?${text}` : '/admin/ai/records'
  }
</script>

<svelte:head><title>{r.title}</title></svelte:head>

<h1>{r.title}</h1>
<p class="text-muted-foreground">{r.intro}</p>
<p><a href="/admin/ai">{r.back}</a></p>

<h2>{r.statsTitle}</h2>
<p class="text-muted-foreground">{r.statsIntro}</p>
<dl data-testid="ai-outcomes" class="my-4 grid grid-cols-1 gap-3 min-[30rem]:grid-cols-2 lg:grid-cols-3">
  {#each ['solved', 'not_solved', 'skipped', 'failed', 'category_exempt', 'cancelled'] as const as key (key)}
    <div class="bg-card rounded-xl border p-4 shadow-xs">
      <dt class="text-sm [overflow-wrap:anywhere]">{r.stats[key]}</dt>
      <dd class="mt-1 text-2xl font-semibold tracking-tight">{number.format(stats[key])}</dd>
    </div>
  {/each}
</dl>
<h3 class="mt-6">{r.nowTitle}</h3>
<dl data-testid="ai-open" class="my-4 grid grid-cols-1 gap-3 min-[30rem]:grid-cols-2 lg:grid-cols-3">
  {#each ['processing', 'awaiting_decision'] as const as key (key)}
    <div class="bg-card rounded-xl border p-4 shadow-xs">
      <dt class="text-sm [overflow-wrap:anywhere]">{r.stats[key]}</dt>
      <dd class="mt-1 text-2xl font-semibold tracking-tight">{number.format(stats[key])}</dd>
    </div>
  {/each}
</dl>
{#if stats.failures.length}
  <h3 class="mt-6">{r.failuresTitle}</h3>
  <Table caption={r.failuresTitle} empty="" isEmpty={false}>
    {#snippet head()}
      <tr><th scope="col">{t.ai.usage.reason}</th><th scope="col">{t.ai.usage.count}</th></tr>
    {/snippet}
    {#each stats.failures as failure (failure.outcome)}
      <tr><th scope="row">{codeLabel(failure.outcome)}</th><td>{number.format(failure.count)}</td></tr>
    {/each}
  </Table>
{/if}

<h2 class="mt-10">{r.listTitle}</h2>
<p class="text-muted-foreground">{r.listIntro}</p>
<form method="get" class="filters max-w-xl" aria-label={r.filter}>
  <div class="field">
    <label for="outcome" class="text-sm leading-none font-medium">{r.outcome}</label>
    <span class="select-wrap"><select id="outcome" name="outcome" value={data.outcome}>
      <option value="">{r.all}</option>
      {#each data.outcomes as outcome (outcome)}
        <option value={outcome}>{r.outcomes[outcome]}</option>
      {/each}
    </select></span>
  </div>
  <div class="actions"><button type="submit" class="secondary">{r.apply}</button></div>
</form>
<Table caption={r.listTitle} empty={r.empty} isEmpty={data.records.items.length === 0}>
  {#snippet head()}
    <tr>
      <th scope="col">{r.ticket}</th>
      <th scope="col">{r.requester}</th>
      <th scope="col">{r.outcome}</th>
      <th scope="col">{r.status}</th>
      <th scope="col">{r.reason}</th>
      <th scope="col">{r.model}</th>
      <th scope="col">{r.submitted}</th>
      <th scope="col">{r.decided}</th>
    </tr>
  {/snippet}
  {#each data.records.items as record (record.id)}
    <tr data-outcome={record.outcome}>
      <th scope="row"><a href={`/admin/submissions/${record.ticket_id}`}>#{record.reference} {record.subject}</a></th>
      <td>{record.requester.display_name} ({record.requester.username})</td>
      <td>{r.outcomes[record.outcome]}</td>
      <td><StatusBadge status={record.status} label={t.statuses[record.status]} /></td>
      <td>{record.outcome_code ? codeLabel(record.outcome_code) : ''}</td>
      <td>{t.ai.providers[record.provider as keyof typeof t.ai.providers] ?? record.provider} · {record.model}</td>
      <td><time datetime={record.created_at}>{when(record.created_at)}</time></td>
      <td>{#if record.decided_at}<time datetime={record.decided_at}>{when(record.decided_at)}</time>{/if}</td>
    </tr>
  {/each}
</Table>
{#if data.cursor || data.records.next_cursor}
  <nav aria-label={r.pages} class="pager">
    {#if data.cursor}<a href={href(data.outcome)}>{r.first}</a>{/if}
    {#if data.records.next_cursor}<a rel="next" href={href(data.outcome, data.records.next_cursor)}>{r.next}</a>{/if}
  </nav>
{/if}

