<script lang="ts">
  import { errorText, messages, type Locale } from '#lib/i18n.ts'

  /** `retry` is the address to load again; it is offered only on the unavailable page (503). */
  let { status, locale, retry }: { status: number; locale: Locale; retry?: string } = $props()
  let t = $derived(messages[locale])
  // Every denial reads the same, so a hidden page's existence is not revealed.
  let kind = $derived<'forbidden' | 'notFound' | 'generic'>(status === 403 ? 'forbidden' : status === 404 ? 'notFound' : 'generic')
</script>

<svelte:head><title>{status === 503 ? t.errorPages.unavailable.title : t.errorPages[kind].title}</title></svelte:head>

{#if status === 503}
  <!-- The API gave no answer. Nothing is known about the session, so no way "home" is promised. -->
  <h1>{t.errorPages.unavailable.title}</h1>
  <p>{errorText(t, { code: 'unavailable' })}</p>
  <!-- A full reload: the address is unchanged, so a client navigation would not load again. -->
  <p><a href={retry ?? '/'} data-sveltekit-reload>{t.errorPages.unavailable.retry}</a></p>
{:else}
  <h1>{t.errorPages[kind].title}</h1>
  <p>{t.errorPages[kind].text}</p>
  <p><a href="/">{t.home}</a></p>
{/if}
