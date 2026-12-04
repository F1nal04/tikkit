<script lang="ts">
  import { invalidateAll } from '$app/navigation'
  import { ApiError, type Language } from '@tikkit/api-client'
  import Alert from '#lib/components/Alert.svelte'
  import ErrorSummary from '#lib/components/ErrorSummary.svelte'
  import Field from '#lib/components/Field.svelte'
  import { api as apiClient } from '#lib/api.ts'
  import { fieldItems, focusFormErrors } from '#lib/a11y.ts'
  import { errorText, fieldText, messages } from '#lib/i18n.ts'
  import type { PageProps } from './$types'

  let { data }: PageProps = $props()
  let t = $derived(messages[data.locale])
  // Initial values only; the inputs own them afterwards.
  // svelte-ignore state_referenced_locally
  let email = $state(data.user?.email ?? '')
  // svelte-ignore state_referenced_locally
  let language = $state<Language>(data.user?.language ?? data.locale)
  let currentPassword = $state('')
  let newPassword = $state('')
  let profile = $state<{ ok?: boolean; error?: unknown; fields?: Record<string, string[]> }>({})
  let password = $state<{ ok?: boolean; error?: unknown; fields?: Record<string, string[]> }>({})

  // Initial values only; the checkboxes own them afterwards.
  // svelte-ignore state_referenced_locally
  let prefs = $state(data.prefs ?? { email: true, in_app: true })
  let prefsState = $state<{ ok?: boolean; error?: unknown }>({})
  async function savePrefs(event: SubmitEvent) {
    event.preventDefault()
    try {
      prefs = await api().request('put', '/api/notification-preferences', { body: prefs })
      prefsState = { ok: true }
    } catch (e) {
      prefsState = { error: e }
      await focusFormErrors()
    }
  }
  const api = () => apiClient(data.locale)
  const languages = $derived([
    { value: 'en', label: t.languages.en },
    { value: 'de', label: t.languages.de },
  ])
  const failure = (e: unknown) => ({
    error: e,
    fields: e instanceof ApiError ? e.fields : {},
  })

  async function saveProfile(event: SubmitEvent) {
    event.preventDefault()
    try {
      await api().request('patch', '/api/auth/me', { body: { email, language } })
      // Reloads the layout, which switches the interface to the new language.
      await invalidateAll()
      profile = { ok: true }
    } catch (e) {
      profile = failure(e)
      await focusFormErrors()
    }
  }

  async function savePassword(event: SubmitEvent) {
    event.preventDefault()
    try {
      await api().request('post', '/api/auth/password', {
        body: { current_password: currentPassword, new_password: newPassword },
      })
      currentPassword = newPassword = ''
      password = { ok: true }
    } catch (e) {
      password = failure(e)
      await focusFormErrors()
    }
  }
</script>

<svelte:head><title>{t.profileTitle}</title></svelte:head>

<div class="max-w-2xl">
<h1>{t.profileTitle}</h1>
<p class="text-muted-foreground">{t.username}: <strong class="text-foreground">{data.user?.username}</strong> · {t.role}: {data.user && t.roles[data.user.role]}</p>
<section class="bg-card mt-6 rounded-xl border p-5 shadow-xs sm:p-6">
<form onsubmit={saveProfile} novalidate>
  {#if profile.error}
    <ErrorSummary
      title={errorText(t, profile.error)}
      items={fieldItems(profile.fields, { email: t.email, language: t.language }, (code) => fieldText(t, code))}
    />
  {/if}
  <Field
    label={t.email}
    name="email"
    type="email"
    autocomplete="email"
    bind:value={email}
    hint={t.emailHint}
    error={fieldText(t, profile.fields?.email?.[0])}
  />
  <Field label={t.language} name="language" bind:value={language} options={languages} />
  {#if profile.ok}<Alert kind="success">{t.saved}</Alert>{/if}
  <div class="actions"><button type="submit">{t.save}</button></div>
</form>
</section>

<section class="bg-card mt-6 rounded-xl border p-5 shadow-xs sm:p-6">
<h2 class="mt-0">{t.changePassword}</h2>
<form onsubmit={savePassword} novalidate>
  {#if password.error}
    <ErrorSummary
      title={errorText(t, password.error)}
      items={fieldItems(password.fields, { current_password: t.currentPassword, new_password: t.newPassword }, (code) => fieldText(t, code))}
    />
  {/if}
  <Field
    label={t.currentPassword}
    name="current_password"
    type="password"
    autocomplete="current-password"
    bind:value={currentPassword}
    error={fieldText(t, password.fields?.current_password?.[0])}
  />
  <Field
    label={t.newPassword}
    name="new_password"
    type="password"
    autocomplete="new-password"
    bind:value={newPassword}
    hint={t.passwordHint}
    error={fieldText(t, password.fields?.new_password?.[0])}
  />
  {#if password.ok}<Alert kind="success">{t.passwordChanged}</Alert>{/if}
  <div class="actions"><button type="submit">{t.changePassword}</button></div>
</form>
</section>

{#if data.prefs}
<section class="bg-card mt-6 rounded-xl border p-5 shadow-xs sm:p-6">
<h2 class="mt-0">{t.notifications.preferences}</h2>
<form onsubmit={savePrefs} novalidate>
  {#if prefsState.error}<ErrorSummary title={errorText(t, prefsState.error)} />{/if}
  <p class="checkbox my-0"><label><input type="checkbox" name="email" bind:checked={prefs.email} /> {t.notifications.email}</label></p>
  <p class="checkbox my-0"><label><input type="checkbox" name="in_app" bind:checked={prefs.in_app} /> {t.notifications.inApp}</label></p>
  <p class="hint my-0">{t.notifications.hint}</p>
  {#if prefsState.ok}<Alert kind="success">{t.saved}</Alert>{/if}
  <div class="actions"><button type="submit">{t.notifications.savePreferences}</button></div>
</form>
</section>
{/if}
</div>
