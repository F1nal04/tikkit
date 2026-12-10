import { ApiError, type Account } from '@tikkit/api-client'
import { expect, test } from 'vitest'
import { apiUnavailable, isPublicPath, redirectFor, saysSignedOut, withLastKnown, type RootData } from './rootSession.ts'

const at = (address: string) => new URL(address, 'http://localhost')
const envelope = (code: 'unauthorized' | 'internal') => ({ error: { code, message: code }, request_id: 'r' }) as ApiError['body']
const account = { id: 'a', username: 'specialist', role: 'specialist' } as unknown as Account
const signedIn: RootData = { locale: 'de', user: account, unread: 2 }
const unknown: RootData = { locale: 'en', user: null, sessionUnknown: true }

test('only a 401 says signed out; an unreachable or failing API is unavailable', () => {
  expect(saysSignedOut(new ApiError(401, envelope('unauthorized')))).toBe(true)
  for (const status of [0, 500, 502, 503, 504]) {
    const e = new ApiError(status, null)
    expect(saysSignedOut(e)).toBe(false)
    expect(apiUnavailable(e)).toBe(true)
  }
  for (const status of [400, 401, 403, 404, 409, 429]) expect(apiUnavailable(new ApiError(status, null))).toBe(false)
  // A timeout or any other thrown value is no answer either.
  expect(saysSignedOut(new Error('aborted'))).toBe(false)
  expect(apiUnavailable(new Error('aborted'))).toBe(false)
})

test('an unknown session never redirects', () => {
  for (const path of ['/', '/queue/1?x=1', '/login', '/login?next=/queue', '/setup', '/admin', '/invite/t']) {
    expect(redirectFor('unknown', at(path))).toBeNull()
  }
})

test('a signed-out visitor goes to the login page and back', () => {
  expect(redirectFor('signed_out', at('/queue/1?view=team'))).toBe('/login?next=%2Fqueue%2F1%3Fview%3Dteam')
  expect(redirectFor('signed_out', at('/'))).toBe('/login')
  for (const path of ['/login', '/forgot-password', '/invite/token', '/reset-password/token']) {
    expect(isPublicPath(path)).toBe(true)
    expect(redirectFor('signed_out', at(path))).toBeNull()
  }
  expect(redirectFor('signed_out', at('/setup'))).toBe('/')
})

test('setup and an existing session keep their redirects', () => {
  expect(redirectFor('setup_required', at('/queue'))).toBe('/setup')
  expect(redirectFor('setup_required', at('/login'))).toBe('/setup')
  expect(redirectFor('setup_required', at('/setup'))).toBeNull()
  expect(redirectFor('signed_in', at('/setup'))).toBe('/')
  expect(redirectFor('signed_in', at('/login'))).toBe('/')
  expect(redirectFor('signed_in', at('/login?next=%2Fqueue%2F1'))).toBe('/queue/1')
  expect(redirectFor('signed_in', at('/login?next=https%3A%2F%2Fevil.example'))).toBe('/')
  expect(redirectFor('signed_in', at('/queue/1'))).toBeNull()
})

test('the browser keeps the last known account while the session is unknown', () => {
  // An answered load is shown as is and remembered.
  expect(withLastKnown(signedIn, null, false)).toEqual({ data: signedIn, last: signedIn })
  // No answer: the account, language, and counts last shown stay.
  const kept = withLastKnown(unknown, signedIn, false)
  expect(kept.data).toEqual({ ...signedIn, sessionUnknown: true })
  expect(kept.last).toBe(signedIn)
  // The answer returns: fresh data replaces it.
  const fresh: RootData = { locale: 'de', user: account }
  expect(withLastKnown(fresh, signedIn, false)).toEqual({ data: fresh, last: fresh })
})

test('an unknown session invents no account', () => {
  // First load: nothing to keep, so the signed-in pages answer 503.
  expect(withLastKnown(unknown, null, false)).toEqual({ data: unknown, last: null })
  // An answered signed-out load forgets the account, e.g. after signing out.
  const out: RootData = { locale: 'en', user: null }
  expect(withLastKnown(out, signedIn, true)).toEqual({ data: out, last: null })
  expect(withLastKnown(unknown, null, false).data.user).toBeNull()
  // Public pages render without an account and drop the memory.
  expect(withLastKnown(unknown, signedIn, true)).toEqual({ data: unknown, last: null })
})
