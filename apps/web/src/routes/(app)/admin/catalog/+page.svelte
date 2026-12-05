<script lang="ts">
  import { invalidateAll } from '$app/navigation'
  import { ApiError, type Schemas } from '@tikkit/api-client'
  import { api as apiClient } from '#lib/api.ts'
  import ErrorSummary from '#lib/components/ErrorSummary.svelte'
  import Field from '#lib/components/Field.svelte'
  import { focusFormErrors } from '#lib/a11y.ts'
  import { errorText, fieldText, messages } from '#lib/i18n.ts'
  import { fieldBody } from './form.ts'
  import type { PageProps } from './$types'

  type IntakeField = Schemas['IntakeField']

  let { data }: PageProps = $props()
  let t = $derived(messages[data.locale])
  let catalog = $derived(data.catalog)
  let newKind = $state<string>('text')
  // The failed form's key and message, shown next to that form.
  let problem = $state<{ at: string; text: string } | null>(null)

  const api = () => apiClient(data.locale)

  async function run(at: string, action: () => Promise<unknown>): Promise<boolean> {
    problem = null
    try {
      await action()
      await invalidateAll()
      return true
    } catch (e) {
      const codes = e instanceof ApiError ? Object.values(e.fields).flat() : []
      const text = codes.length
        ? codes.map((code) => (code === 'taken' ? t.catalog.taken : fieldText(t, code))).join(' ')
        : errorText(t, e)
      problem = { at, text }
      await focusFormErrors()
      return false
    }
  }

  /** Submit handler; `fresh` forms (creation) are cleared after success. */
  const submit =
    (at: string, send: (form: FormData) => Promise<unknown>, fresh = false) =>
    async (event: SubmitEvent) => {
      event.preventDefault()
      const form = event.currentTarget as HTMLFormElement
      if ((await run(at, () => send(new FormData(form)))) && fresh) {
        form.reset()
        newKind = 'text'
      }
    }

  const order = {
    categories: (ids: string[]) => api().request('put', '/api/categories/order', { body: { ids } }),
    priorities: (ids: string[]) => api().request('put', '/api/priorities/order', { body: { ids } }),
    fields: (ids: string[]) => api().request('put', '/api/intake-fields/order', { body: { ids } }),
  }
  const archive = {
    categories: (id: string, archived: boolean) =>
      api().request('patch', '/api/categories/{id}', { path: { id }, body: { archived } }),
    priorities: (id: string, archived: boolean) =>
      api().request('patch', '/api/priorities/{id}', { path: { id }, body: { archived } }),
    fields: (id: string, archived: boolean) =>
      api().request('patch', '/api/intake-fields/{id}', { path: { id }, body: { archived } }),
  }
  type Kind = keyof typeof order

  function move(kind: Kind, items: { id: string }[], index: number, by: -1 | 1) {
    const ids = items.map((i) => i.id)
    ;[ids[index], ids[index + by]] = [ids[index + by], ids[index]]
    return run(kind, () => order[kind](ids))
  }

  const named = (f: FormData) => String(f.get('name') ?? '')
</script>

<svelte:head><title>{t.catalog.title}</title></svelte:head>

{#snippet problemAt(at: string)}
  {#if problem?.at === at}<ErrorSummary title={problem.text} />{/if}
{/snippet}

{#snippet controls(kind: Kind, items: { id: string; archived: boolean }[], index: number, name: string)}
  <div class="actions">
    <button
      type="button"
      class="secondary w-10 px-0"
      aria-label="{t.catalog.moveUp}: {name}"
      disabled={index === 0}
      onclick={() => move(kind, items, index, -1)}>↑</button
    >
    <button
      type="button"
      class="secondary w-10 px-0"
      aria-label="{t.catalog.moveDown}: {name}"
      disabled={index === items.length - 1}
      onclick={() => move(kind, items, index, 1)}>↓</button
    >
    <button type="button" class="secondary" onclick={() => run(kind, () => archive[kind](items[index].id, !items[index].archived))}>
      {items[index].archived ? t.catalog.restore : t.catalog.archive}
    </button>
  </div>
{/snippet}

{#snippet fieldInputs(field: IntakeField)}
  <label>{t.catalog.label} <input name="label" value={field.label} required maxlength="100" /></label>
  <label>{t.catalog.guidance} <textarea name="guidance" maxlength="1000" value={field.guidance} class="min-h-24"></textarea></label>
  <label class="check"><input type="checkbox" name="required" checked={field.required} /> {t.catalog.required}</label>
  <fieldset class="grid gap-2">
    <legend>{t.catalog.showFor}</legend>
    {#each catalog.categories as c (c.id)}
      <label class="check">
        <input type="checkbox" name="category_ids" value={c.id} checked={field.category_ids.includes(c.id)} />
        {c.name}{c.archived ? ` (${t.catalog.archived})` : ''}
      </label>
    {/each}
  </fieldset>
  {#if field.kind === 'select'}
    <label class="check"><input type="checkbox" name="allow_other" checked={field.allow_other} /> {t.catalog.allowOther}</label>
    <fieldset class="grid gap-3">
      <legend>{t.catalog.choices}</legend>
      {#each field.choices as choice (choice.id)}
        <div class="row">
          <input type="hidden" name="choice_id" value={choice.id} />
          <input name="choice_label" value={choice.label} aria-label={t.catalog.label} required maxlength="100" class="w-auto flex-1 basis-48" />
          <label class="check">
            <input type="checkbox" name="choice_archived" value={choice.id} checked={choice.archived} />
            {t.catalog.archived}
          </label>
        </div>
      {/each}
      <label class="grid gap-2 text-sm leading-none font-medium">{t.catalog.newChoices} <textarea name="new_choices" class="min-h-24"></textarea></label>
    </fieldset>
  {/if}
{/snippet}

<h1>{t.catalog.title}</h1>
<p class="text-muted-foreground">{t.catalog.intro}</p>
<p class="hint">{t.catalog.archivedHint}</p>

<section class="bg-card mt-6 rounded-xl border p-5 shadow-xs sm:p-6">
<h2 class="mt-0">{t.catalog.categories}</h2>
{@render problemAt('categories')}
<ul class="my-0 list-none divide-y p-0">
  {#each catalog.categories as c, i (c.id)}
    <li class="row items-end justify-between gap-3 py-3">
      <form
        class="row min-w-0 flex-1 basis-80 items-end"
        onsubmit={submit('categories', (f) =>
          api().request('patch', '/api/categories/{id}', {
            path: { id: c.id },
            body: { name: named(f), skip_ai: f.has('skip_ai') },
          }),
        )}
      >
        <label class="grid min-w-0 flex-1 basis-56 gap-2 text-sm leading-none font-medium">{t.catalog.name} <input name="name" value={c.name} required maxlength="100" /></label>
        <label class="check min-h-10"><input type="checkbox" name="skip_ai" checked={c.skip_ai} /> {t.catalog.skipAi}</label>
        {#if c.archived}<span class="tag self-center">{t.catalog.archived}</span>{/if}
        <button type="submit" class="secondary" aria-label="{t.save}: {c.name}">{t.save}</button>
      </form>
      {@render controls('categories', catalog.categories, i, c.name)}
    </li>
  {:else}
    <li class="text-muted-foreground py-3">{t.catalog.none}</li>
  {/each}
</ul>
<form
  class="mt-2 border-t pt-5 [&>label:not(.check)]:max-w-2xl"
  onsubmit={submit(
    'category-new',
    (f) => api().request('post', '/api/categories', { body: { name: named(f), skip_ai: f.has('skip_ai') } }),
    true,
  )}
>
  {@render problemAt('category-new')}
  <label>{t.catalog.name} <input name="name" required maxlength="100" /></label>
  <label class="check">
    <input type="checkbox" name="skip_ai" aria-describedby="skip-ai-hint" />
    {t.catalog.skipAi}
  </label>
  <p class="hint -mt-2 mb-0" id="skip-ai-hint">{t.catalog.skipAiHint}</p>
  <button type="submit" class="justify-self-start">{t.catalog.add}</button>
</form>
</section>

<section class="bg-card mt-6 rounded-xl border p-5 shadow-xs sm:p-6">
<h2 class="mt-0">{t.catalog.priorities}</h2>
<p class="hint mt-0">{t.catalog.prioritiesHint}</p>
{@render problemAt('priorities')}
<ul class="my-0 list-none divide-y p-0">
  {#each catalog.priorities as p, i (p.id)}
    <li class="row items-end justify-between gap-3 py-3">
      <form
        class="row min-w-0 flex-1 basis-80 items-end"
        onsubmit={submit('priorities', (f) =>
          api().request('patch', '/api/priorities/{id}', { path: { id: p.id }, body: { name: named(f) } }),
        )}
      >
        <label class="grid min-w-0 flex-1 basis-56 gap-2 text-sm leading-none font-medium">{t.catalog.name} <input name="name" value={p.name} required maxlength="100" /></label>
        {#if p.archived}<span class="tag self-center">{t.catalog.archived}</span>{/if}
        <button type="submit" class="secondary" aria-label="{t.save}: {p.name}">{t.save}</button>
      </form>
      {@render controls('priorities', catalog.priorities, i, p.name)}
    </li>
  {:else}
    <li class="text-muted-foreground py-3">{t.catalog.none}</li>
  {/each}
</ul>
<form
  class="mt-2 border-t pt-5 [&>label:not(.check)]:max-w-2xl"
  onsubmit={submit('priority-new', (f) => api().request('post', '/api/priorities', { body: { name: named(f) } }), true)}
>
  {@render problemAt('priority-new')}
  <label>{t.catalog.name} <input name="name" required maxlength="100" /></label>
  <button type="submit" class="justify-self-start">{t.catalog.add}</button>
</form>
</section>

<section class="bg-card mt-6 rounded-xl border p-5 shadow-xs sm:p-6">
<h2 class="mt-0">{t.catalog.fields}</h2>
{@render problemAt('fields')}
<ul class="my-0 list-none divide-y p-0">
  {#each catalog.fields as field, i (field.id)}
    <li class="flex flex-wrap items-start justify-between gap-3 py-3">
      <details class="min-w-0 flex-1 basis-80">
        <summary class="flex min-h-10 cursor-pointer items-center gap-2 font-medium [overflow-wrap:anywhere]">
          {field.label} ({t.catalog.kinds[field.kind]}){field.archived ? ` — ${t.catalog.archived}` : ''}
        </summary>
        <form
          class="mt-3 max-w-2xl"
          onsubmit={submit('fields', (f) =>
            api().request('patch', '/api/intake-fields/{id}', { path: { id: field.id }, body: fieldBody(f) }),
          )}
        >
          {@render fieldInputs(field)}
          <button type="submit" class="justify-self-start">{t.save}</button>
        </form>
      </details>
      {@render controls('fields', catalog.fields, i, field.label)}
    </li>
  {:else}
    <li class="text-muted-foreground py-3">{t.catalog.none}</li>
  {/each}
</ul>
<div class="mt-2 border-t pt-5">
<h3 class="mt-0">{t.catalog.addField}</h3>
<form
  class="max-w-2xl"
  onsubmit={submit(
    'field-new',
    (f) => api().request('post', '/api/intake-fields', { body: { ...fieldBody(f), kind: newKind as IntakeField['kind'] } }),
    true,
  )}
>
  {@render problemAt('field-new')}
  <Field
    name="kind"
    label={t.catalog.kind}
    bind:value={newKind}
    options={[{ value: 'text', label: t.catalog.kinds.text }, { value: 'select', label: t.catalog.kinds.select }]}
  />
  {@render fieldInputs({
    id: '',
    label: '',
    guidance: '',
    kind: newKind as IntakeField['kind'],
    required: false,
    allow_other: false,
    category_ids: [],
    choices: [],
    archived: false,
  })}
  <button type="submit" class="justify-self-start">{t.catalog.addField}</button>
</form>
</div>
</section>
