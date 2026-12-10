import { type RootData, withLastKnown } from './rootSession.ts'

// Set when a signed-in request is answered 401, e.g. the session expired while a form was open.
// Browser-only state: the server never writes it, so SSR cannot leak it between requests.
export const session = $state({ expired: false })

// The root layout data of the last load the API answered. Browser-only for the same reason.
let last: RootData | null = null

/** Root layout data for the browser: an unknown session keeps the last known account. */
export function lastKnown(data: RootData, publicPath: boolean): RootData {
  const result = withLastKnown(data, last, publicPath)
  last = result.last
  return result.data
}
