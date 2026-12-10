import { ApiError, type Account, type Schemas } from '@tikkit/api-client'
import type { Locale } from './i18n.ts'
import { safeNext } from './redirect.ts'

/**
 * What the root layout knows about the visitor. `unknown` means the API gave no answer
 * (unreachable, 5xx, or anything else that is not a plain "not signed in"): it is neither
 * signed in nor signed out, and nothing may redirect to the login page because of it.
 */
export type SessionState = 'signed_in' | 'signed_out' | 'setup_required' | 'unknown'

export type RootData = {
  locale: Locale
  user: Account | null
  /** Set when the session could not be determined; `user` then says nothing. */
  sessionUnknown?: true
  unread?: number
  organization?: Schemas['OrganizationSettings']
  restoreMode?: boolean
}

/** The API gave no answer: unreachable (status 0) or failing (5xx). Other statuses are real answers. */
export function apiUnavailable(e: unknown): boolean {
  return e instanceof ApiError && (e.status === 0 || e.status >= 500)
}

/** Only a 401 says "not signed in"; every other failure of the session lookup leaves it unknown. */
export function saysSignedOut(e: unknown) {
  return e instanceof ApiError && e.status === 401
}

/** Pages reachable without a session. Other pages redirect to /login. */
const PUBLIC = new Set(['/login', '/setup', '/forgot-password'])
const PUBLIC_PREFIXES = ['/invite/', '/reset-password/']

export function isPublicPath(path: string) {
  return PUBLIC.has(path) || PUBLIC_PREFIXES.some((p) => path.startsWith(p))
}

/** Where the root layout sends the visitor, or null to render the requested page. */
export function redirectFor(state: SessionState, url: Pick<URL, 'pathname' | 'search' | 'searchParams'>): string | null {
  // No answer is no reason to move: the page (or the 503 page) renders where the visitor is.
  if (state === 'unknown') return null
  const path = url.pathname
  if (state === 'setup_required') return path === '/setup' ? null : '/setup'
  if (path === '/setup') return '/'
  if (state === 'signed_in') return path === '/login' ? (safeNext(url.searchParams.get('next')) ?? '/') : null
  if (isPublicPath(path)) return null
  // Remember where the visitor was headed so signing in returns there.
  const next = safeNext(path + url.search)
  return next && next !== '/' ? `/login?next=${encodeURIComponent(next)}` : '/login'
}

/**
 * Browser side of an unknown session: keep showing the account the last answered load
 * returned, so a reload during an API outage keeps the shell, the page, and its unsent
 * input. Display only: the API authorizes every request itself. Public pages never reuse
 * it (they render without an account), and a first load has nothing to reuse.
 */
export function withLastKnown(data: RootData, last: RootData | null, publicPath: boolean): { data: RootData; last: RootData | null } {
  if (!data.sessionUnknown) return { data, last: data.user ? data : null }
  if (publicPath) return { data, last: null }
  return { data: last ? { ...last, sessionUnknown: true } : data, last }
}
