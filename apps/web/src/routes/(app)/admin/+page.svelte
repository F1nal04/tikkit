<script lang="ts">
  import { messages } from '#lib/i18n.ts'
  import { NAV } from '#lib/nav.ts'
  import type { PageProps } from './$types'

  let { data }: PageProps = $props()
  let t = $derived(messages[data.locale])
  // Whatever the sidebar lists under Administration, so new sections show up without touching this page.
  const sections = NAV.filter((item) => item.section === 'admin' && item.href !== '/admin')
</script>

<svelte:head><title>{t.adminHomeTitle}</title></svelte:head>

<h1>{t.adminHomeTitle}</h1>
<p class="text-muted-foreground">{t.adminHomeIntro}</p>
<ul class="mt-6 grid list-none gap-3 p-0 sm:grid-cols-2 xl:grid-cols-3">
  {#each sections as item (item.href)}
    <li>
      <a
        href={item.href}
        class="bg-card hover:bg-accent flex min-h-16 items-center rounded-xl border px-5 py-4 font-medium no-underline shadow-xs transition-colors"
        >{t.nav[item.key]}</a
      >
    </li>
  {/each}
</ul>
