import { browser } from '$app/env'
import { isPublicPath } from '#lib/rootSession.ts'
import { lastKnown } from '#lib/session.svelte.ts'
import type { LayoutLoad } from './$types'

// While the API gives no answer about the session, the browser keeps the account it last
// showed (see `withLastKnown`). The server has no such memory and passes the data through.
export const load: LayoutLoad = ({ data, url }) => (browser ? lastKnown(data, isPublicPath(url.pathname)) : data)
