<script lang="ts">
  import type { Snippet } from 'svelte'
  import { type Locale } from '#lib/i18n.ts'
  import LanguageSelect from './LanguageSelect.svelte'

  let { locale, children }: { locale: Locale; children: Snippet } = $props()
</script>

<div class="bg-muted/40 flex min-h-screen flex-col">
  <header class="mx-auto flex w-full max-w-screen-xl items-end justify-between gap-4 px-4 py-4 sm:px-6">
    <a href="/" class="pb-2.5 text-[0.9375rem] font-semibold no-underline">Tikkit</a>
    <div class="w-40"><LanguageSelect {locale} user={null} /></div>
  </header>
  <main id="main" tabindex="-1" class="mx-auto w-full max-w-md flex-1 px-4 pt-6 pb-16 sm:pt-12">
    <div class="bg-card rounded-xl border p-6 shadow-sm sm:p-8">{@render children()}</div>
  </main>
</div>
