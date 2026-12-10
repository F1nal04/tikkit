import { redirect } from '@sveltejs/kit'
import { type Account, createClient } from '@tikkit/api-client'
import { pageLocale } from '#lib/i18n.ts'
import { redirectFor, saysSignedOut, type RootData, type SessionState } from '#lib/rootSession.ts'
import type { LayoutServerLoad } from './$types'

// Navigation aid only: the API enforces authentication and setup state itself.
export const load: LayoutServerLoad = async ({ locals, fetch, url }): Promise<RootData> => {
  const api = createClient({ fetch, language: locals.locale })
  let user: Account | null = null
  let state: SessionState
  try {
    user = await api.request('get', '/api/auth/me')
    state = 'signed_in'
  } catch (e) {
    // Only an answered 401 means "not signed in". An unreachable or failing API says nothing
    // about the session, so it must not send a signed-in visitor to the login page.
    state = saysSignedOut(e)
      ? await api.request('get', '/api/setup').then(
          (s): SessionState => (s.setup_required ? 'setup_required' : 'signed_out'),
          (): SessionState => 'unknown',
        )
      : 'unknown'
  }
  const target = redirectFor(state, url)
  if (target) redirect(303, target)
  locals.locale = pageLocale(locals.locale, url.searchParams.get('lang'), user?.language)
  // Signed-in pages answer 503 below (`(app)/+layout.ts`); in the browser `+layout.ts` keeps the last known account.
  if (state === 'unknown') return { locale: locals.locale, user: null, sessionUnknown: true }
  const organization = user ? await api.request('get', '/api/organization').catch(() => null) : null
  const unread = user
    ? await api.request('get', '/api/notifications/unread').then((r) => r.count).catch(() => 0)
    : 0
  // Only Admins are told; the readiness probe is public, so no extra API surface is needed.
  const restoreMode =
    user?.role === 'admin' &&
    (await api.request('get', '/api/ready').then((r) => r.restore_mode).catch(() => false))
  return {
    locale: locals.locale,
    user,
    ...(unread ? { unread } : {}),
    ...(organization ? { organization } : {}),
    ...(restoreMode ? { restoreMode } : {}),
  }
}
