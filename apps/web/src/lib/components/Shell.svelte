<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { Account } from '@tikkit/api-client'
  import BellIcon from '@lucide/svelte/icons/bell'
  import MenuIcon from '@lucide/svelte/icons/menu'
  import { messages, type Locale } from '#lib/i18n.ts'
  import { activeHref, activeMainHref, adminNav, mainNavFor } from '#lib/nav.ts'
  import { session } from '#lib/session.svelte.ts'
  import { Button } from '#lib/components/ui/button/index.ts'
  import { cn } from '#lib/utils.ts'
  import Alert from './Alert.svelte'
  import LanguageSelect from './LanguageSelect.svelte'

  type Props = {
    user: Account
    locale: Locale
    path: string
    /** The organization's name, shown beside the product name when set. */
    brand?: string
    /** Unread in-app notifications. */
    unread?: number
    onlogout: () => void
    children: Snippet
  }
  let { user, locale, path, brand, unread = 0, onlogout, children }: Props = $props()
  let t = $derived(messages[locale])
  let links = $derived(mainNavFor(user.role))
  let current = $derived(activeMainHref(path))
  let adminLinks = $derived(adminNav(user.role, path))
  let adminCurrent = $derived(activeHref(path))
  let initials = $derived(
    (user.display_name || user.username)
      .split(/\s+/)
      .filter(Boolean)
      .slice(0, 2)
      .map((word) => word[0]!.toUpperCase())
      .join(''),
  )
  // The menu toggle exists only once scripts run, so without JavaScript the navigation simply stays open.
  let mounted = $state(false)
  let open = $state(false)
  let accountOpen = $state(false)
  let accountMenu = $state<HTMLElement>()
  let accountButton = $state<HTMLElement>()
  $effect(() => {
    mounted = true
  })
  $effect(() => {
    path
    open = false
    accountOpen = false
  })

  // The account menu closes on Escape (focus returns to its button) and on a click outside it.
  function onkeydown(event: KeyboardEvent) {
    if (event.key === 'Escape' && accountOpen) {
      accountOpen = false
      accountButton?.focus()
    }
  }
  function onclick(event: MouseEvent) {
    if (accountOpen && !accountMenu?.contains(event.target as Node)) accountOpen = false
  }
</script>

<svelte:window {onkeydown} {onclick} />

<div class="flex min-h-screen flex-col">
  <header class="bg-background relative z-40 border-b">
    <div class="mx-auto flex max-w-screen-xl flex-wrap items-center gap-x-6 gap-y-1 px-4 py-2.5 sm:px-6">
      <a href="/" class="flex min-w-0 items-baseline gap-2 text-[0.9375rem] no-underline">
        <span class="font-semibold">Tikkit</span>
        {#if brand && brand !== 'Tikkit'}<span class="text-muted-foreground truncate">{brand}</span>{/if}
      </a>

      <nav
        id="app-menu"
        aria-label={t.mainNavigation}
        class={cn('order-last basis-full md:order-none md:basis-auto', mounted && !open && 'max-md:hidden')}
      >
        <ul class="m-0 flex list-none flex-col gap-0.5 p-0 pb-2 md:flex-row md:pb-0">
          {#each links as item (item.href)}
            <li>
              <a
                href={item.href}
                aria-current={item.href === current ? (item.href === adminCurrent || item.href !== '/admin' ? 'page' : 'true') : undefined}
                class="text-muted-foreground hover:text-foreground aria-[current]:text-foreground aria-[current]:max-md:bg-muted block rounded-md px-2.5 py-2 font-medium no-underline transition-colors md:py-1.5"
              >{t.nav[item.key]}</a>
            </li>
          {/each}
        </ul>
      </nav>

      <div class="ms-auto flex items-center gap-1.5">
        <a
          href="/notifications"
          class="hover:bg-accent relative inline-flex size-10 items-center justify-center rounded-md no-underline"
          aria-current={path === '/notifications' ? 'page' : undefined}
        >
          <BellIcon class="size-[1.125rem]" aria-hidden="true" />
          <span class="sr-only">{t.notifications.bell}</span>
          {#if unread > 0}
            <span class="bg-primary text-primary-foreground absolute end-1 top-1 min-w-4 rounded-full px-1 text-center text-[0.6875rem] leading-4 font-medium">
              {unread}<span class="sr-only"> {t.notifications.unread}</span>
            </span>
          {/if}
        </a>

        <div class="relative" bind:this={accountMenu}>
          <button
            type="button"
            bind:this={accountButton}
            data-slot="account-button"
            class="bg-muted hover:bg-accent inline-flex size-10 cursor-pointer items-center justify-center rounded-full border-0 text-xs font-medium"
            aria-expanded={accountOpen}
            aria-controls="account-menu"
            onclick={() => (accountOpen = !accountOpen)}
          >
            <span aria-hidden="true">{initials}</span>
            <span class="sr-only">{t.accountMenu}</span>
          </button>
          <section
            id="account-menu"
            aria-labelledby="account-heading"
            class={cn('bg-popover text-popover-foreground absolute end-0 top-12 z-50 grid w-72 gap-3 rounded-lg border p-4 shadow-md', !accountOpen && 'hidden')}
          >
            <h2 id="account-heading" class="sr-only">{t.account}</h2>
            <div>
              <p class="m-0">{t.signedInAs} <strong class="font-medium">{user.username}</strong></p>
              <p class="text-muted-foreground m-0">{t.role}: <span>{t.roles[user.role]}</span></p>
            </div>
            <a href="/profile" class="font-medium" aria-current={path === '/profile' ? 'page' : undefined}>{t.profile}</a>
            <LanguageSelect {locale} {user} />
            <Button variant="outline" class="h-10" onclick={onlogout}>{t.signOut}</Button>
          </section>
        </div>

        {#if mounted}
          <Button
            variant="ghost"
            class="h-10 md:hidden"
            aria-expanded={open}
            aria-controls="app-menu"
            onclick={() => (open = !open)}
          >
            <MenuIcon aria-hidden="true" />{t.menu}
          </Button>
        {/if}
      </div>
    </div>
  </header>

  <div class={cn('mx-auto w-full max-w-screen-xl flex-1 px-4 sm:px-6', adminLinks.length && 'md:grid md:grid-cols-[13rem_minmax(0,1fr)] md:gap-10')}>
    {#if adminLinks.length}
      <nav aria-label={t.adminNavigation} class="max-md:-mx-4 max-md:border-b md:py-8">
        <ul class="m-0 flex list-none flex-wrap gap-1 p-0 max-md:px-4 max-md:py-3 md:flex-col md:gap-0.5">
          {#each adminLinks as item (item.href)}
            <li>
              <a
                href={item.href}
                aria-current={item.href === adminCurrent ? 'page' : undefined}
                class="text-muted-foreground hover:text-foreground hover:bg-accent aria-[current=page]:bg-muted aria-[current=page]:text-foreground block rounded-md px-3 py-2 font-medium no-underline max-md:border max-md:py-1.5 max-md:aria-[current=page]:border-transparent"
              >{t.nav[item.key]}</a>
            </li>
          {/each}
        </ul>
      </nav>
    {/if}
    <main id="main" tabindex="-1" class="min-w-0 py-6 sm:py-8">
      {#if session.expired}
        <Alert>
          <strong>{t.sessionExpired}</strong>
          {t.sessionExpiredHint}
          <a href="/login?next={encodeURIComponent(path)}" target="_blank" rel="noopener">{t.signInNewTab}</a>
        </Alert>
      {/if}
      {@render children()}
    </main>
  </div>
</div>
