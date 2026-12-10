# Frontend structure

Navigation and route guards are a convenience: Rust enforces every permission
(see [authorization.md](authorization.md)).

## Layouts

- `routes/+layout.server.ts` loads the session and redirects: signed-out visitors go to
  `/login?next=<path>`, uninitialized deployments to `/setup`. Only an answered `401` from
  `GET /api/auth/me` means "signed out". When the API gives no answer about the session
  (unreachable, `5xx`, or `/api/setup` failing), the session is *unknown*
  (`src/lib/rootSession.ts`): nothing redirects, and the layout data carries
  `sessionUnknown: true` with `user: null`.
- `routes/+layout.ts` handles an unknown session in the browser: it keeps the layout data
  of the last answered load (account, language, organization, unread count), so a reload or
  link click during an API restart keeps the shell, the page, and its unsent input, and the
  page shows its own unavailable state (below). This is display only; the API authorizes
  every request. Public pages never reuse the remembered account. On a first full page load
  there is nothing to keep: public pages render as for a visitor, and signed-in pages answer
  `503` from `(app)/+layout.ts` with the "Service unavailable" page (`ErrorView`) in the
  public shell, which offers a reload of the same address. Never treat `user: null` as
  "signed out" without checking `sessionUnknown`.
- `routes/+layout.svelte` picks the shell: `Shell` (signed in: a top bar with "Tikkit" and
  the organization's name, the main navigation by role, notifications, and an account menu
  behind the initials with username, role, profile, language select, and sign out; on phones
  the navigation folds behind a Menu button) or `PublicShell`
  (login, setup, invitation, password recovery). One shell serves requester, staff, and
  Admin, because roles differ in which navigation entries they see, not in layout.
- `routes/(app)/` holds every signed-in page. Its `+layout.ts` calls `canAccess` and
  answers `403` for denied paths. The `403` and `404` pages render inside the shell and
  read the same, so a hidden page's existence is not revealed.

## Adding a page

1. Create the route under `routes/(app)/…` (pages render inside `<main>`; start with an `<h1>`).
2. Add an entry to `NAV` in `src/lib/nav.ts` and its label to `nav` in both
   `src/lib/i18n/{en,de}.ts`. It shows only to roles that may open its `href`.
3. Restrict a new prefix in `GUARDS` (same file). `/admin`, `/queue`, and `/team` are
   already covered, so pages below them need no guard entry. A page that loads data should
   `await parent()` first so a denied route never fetches.

The header lists everything outside administration plus one Administration entry
(`mainNavFor` in `src/lib/nav.ts`). Every page under `/admin` gets the full administration
menu beside the content (`adminNav`; a wrapping row on phones).

## Styling

Tailwind CSS v4 with the shadcn-svelte design tokens and components. `src/app.css` holds
the tokens (light and dark), base styles that make plain elements (`button`, `input`,
`select`, `table`, …) look like the shadcn components, and a few shared classes (`.field`,
`.filters`, `.tabs`, `.facts`, `.timeline`, …). shadcn-svelte components are vendored in
`src/lib/components/ui/` (only those that render plain HTML elements; controls that would
replace native `<select>`, checkboxes, or `<dialog>` are not used, so GET forms work before
hydration and tests can find controls by role). Pages have no `<style>` blocks; use
utilities and these classes. Rules that keep the suite green: no inline `style=` (CSP),
long labels must wrap (buttons and badges wrap, nothing may scroll sideways at 320px or at
200% text), controls are at least 44px tall below `md`, and colour only reinforces text.

The queue's initial JavaScript budget (200 KiB gzip, `ops/load/queue-budget.mjs`, see
[performance-baseline.md](performance-baseline.md)) still favours small vendored components:
they depend on no component or icon library. `cn` (`#lib/utils.ts`) and `tv`
(`ui/variants.ts`) merge classes with tailwind-merge, as stock shadcn-svelte does, so a
`class` passed to a component replaces a conflicting default. Keep the sizes the app uses as
the component's defaults and override at the call site only where a page differs. Icons are
inline Lucide paths in `Icon.svelte`; add a path there rather than a dependency.

## Shared controls (`src/lib/components/`)

| Component | Use |
| --- | --- |
| `Field` | Label, hint, and API field error linked with `aria-describedby`; `bind:value` keeps input after a failed request. `options` renders a select. |
| `Alert` | `error` (announced), `success`/`info` (polite). |
| `Table` | Caption, scroll region reachable by keyboard, and empty state. |
| `Dialog` | Native modal `<dialog>`: focus trap, Escape, labelled by its title. |
| `EmptyState`, `Loading`, `StatusBadge`, `ErrorView` | Empty, loading, status (text plus stable `data-status`), and error pages. |

Browser actions use `api(locale)` from `src/lib/api.ts`, which flags an expired session
(`401 unauthorized`). `Shell` then shows a banner with a sign-in link that opens in a new
tab, so the open form and its unsent input stay on the page.

Language: `LanguageSelect` sets the `lang` cookie, saves the account preference when
signed in, and reloads only layout data, so mounted forms keep their input.

## Operator queues (`/queue`)

One page serves every queue view (`general`, `team`, `mine`, and the Admin-only
`all`), as tabs with open-work counts from `GET /api/queue/counts`. The address bar
is the whole state: `?view=&q=&status=&category_id=&priority_id=&unassigned=true&sort=&cursor=`.
`src/lib/queue.ts` parses it (unknown values fall back to defaults) and builds the
tab, filter-reset, and pagination links; the filter form is a plain `GET`, so it
works before hydration. Pages go forward with the API's cursor ("Next page") or back
to the first page; there is no previous-page link because the cursor is one-way.
The load function keeps the page when the API is unreachable (`status` 0 or 5xx,
`apiUnavailable` in `src/lib/rootSession.ts`, shared by every page that has this state)
and shows an alert with a retry button that reruns the load; any other error is a
real answer and goes to the error page. Ages render after mount (relative to the
clock), so server and client markup agree; until then the UTC creation time shows.
Server rules, filters, and visibility: [queues.md](queues.md).

The search box is a field of the same form (`q`); a search the API rejects as too
short or long keeps the page and shows the field error. Saved views list as links
built from their filters minus the `stale` ones the API reports (with a note naming
them); saving posts the current filters without the cursor. Row checkboxes and a
page-wide checkbox select tickets; the bulk bar then offers the actions the role can
use (assignment only with `GET /api/queue/bulk-options` assignees, no claiming for
Admins) and sends each ticket with the `updated_at` it was listed with. The result
names each ticket that did not change and why, in a polite live region; failed
tickets stay selected and the page reloads for fresh versions.

Open queue and staff detail pages stay current with `poll` (`src/lib/poll.ts`):
every 15 seconds while the tab is visible, and at once when it becomes visible or
comes back online, they fetch the change marker (`QueueCounts.version`,
`GET /api/tickets/{id}/activity`) loaded with the page and rerun the load when it
differs. Unsent replies, summaries, and selections live in component state and
survive; if any were present, the detail page says someone else updated the
ticket. A `4xx` poll (signed out, transferred, removed from the team) reruns the
load too, so the page turns into that answer instead of showing stale data. An
unavailable page retries on the same timer. Leaving the page clears the timer;
a request still in flight does not reload the page that replaced it. Details:
[lifecycle.md](lifecycle.md#concurrent-edits-and-refreshing).

## Ticket form (`routes/(app)/tickets/new`)

One form for every category; the category only decides which conditional fields appear
(`visibleFields` in `src/lib/intake.ts`, from `GET /api/catalog`). Server rules stay
authoritative: `validate` mirrors them for convenience and uses the API's field-error keys
(`subject`, `category_id`, `answers.<field id>`), so server errors render through the same `Field`
controls.

- **Hidden answers** are kept in the browser (switching the category back restores them) but
  `toIntake` never puts them in a draft save or submission, and the form says which ones are not sent.
- **Autosave:** the form saves a draft about a second after the last change, one request at a
  time, using the draft's `version`. A `409`/`404` (changed or removed elsewhere) stops saving and
  asks the user to load the saved version or keep their own as a new draft; nothing is overwritten
  silently. Resuming a draft that names an archived category, priority, or choice empties that
  input and lists what could not be restored; the saved copy is only rewritten after the next edit.
  Leaving the page saves a pending edit and drops the timer.
- **Submission:** a draft in progress is submitted through its draft endpoint (so it leaves the
  list), otherwise through `POST /api/tickets`. That endpoint submits the saved copy, so when the
  visible form differs from it (answers resume could not restore) the visible intake is written
  first. `attemptFor` keeps one idempotency key per identical request and issues a new one when the
  input changed; the submit button and handler ignore clicks while a request runs.
- **AI:** with `GET /api/ai/policy` reporting AI on, the form discloses what is sent to the
  external AI provider (or that the category bypasses AI) and offers a skip checkbox only when
  the policy allows it; with AI off it says nothing about AI
  ([ai-requester-step.md](ai-requester-step.md)).
- A submission routed to AI goes to `/tickets/{id}`, where the AI step continues. Otherwise the
  receipt shows the reference, status, category, and the priority the requester chose, and why
  no AI suggestion was created when AI is on; the full ticket view is `/tickets/{id}`.

## Requester history and detail

`/` lists only the signed-in account's own submissions, in pages of 25. The
address bar keeps `status`, `from`, `until` (inclusive UTC calendar dates), and
`cursor`; filter submission resets pagination. The API applies ownership,
status and creation bounds before its limit. Empty and unavailable states offer
clear recovery links or a retry.

`/tickets/{id}` serves the requester view: frozen intake and screenshots,
current handling team/assignee display names, public conversation (paged oldest
first), and public status history. It rejects the staff view; staff detail is a
separate workflow. All authored text is escaped plain
text with preserved line breaks. Images use only authorized screenshot ID URLs;
there are no edit/delete controls. AI-solved history is permanently read-only.

The AI step is the first section of this page (`AiStep.svelte`, state logic in
`src/lib/aiStep.ts`): the wait, the one stored suggestion with "Solved" and
"Still need help", the support receipts, and the final AI-solved receipt.
While that step is undecided the page polls the ticket's change marker every 3
seconds and stops once it is settled. Details:
[ai-requester-step.md](ai-requester-step.md).

Actions are affordances from current policy/state; Rust's lifecycle remains the
authority. Resolution decisions send the displayed proposal version, rejection
is independent of the reopen toggle, deadlines and timeout closure are explicit,
and cancellation requires a reason. After `403`/`409`, refresh the detail/policy
and announce the conflict without a success claim or clearing unsent input.
Use Refresh to discover reassignment, transfers, messages, or policy changes
(outside the AI step, this page does not poll).
Reply retries reuse the idempotency key for identical content and screenshots;
changed input gets a new key. Uploads finish before sending. Language changes
keep mounted input. A reply that becomes unavailable is retained, disabled,
until the current lifecycle permits sending again.

## Admin submission view (`/admin/submissions`)

Every submitted ticket for Admins, with filters for category, status,
resolution source, AI outcome, and submission dates (inclusive UTC days) kept
in the address bar (`src/lib/submissions.ts` parses them; unknown values fall
back to "all"). A row opens `/admin/submissions/{id}`: overview, frozen intake
and screenshots, the AI attempt with its suggestion as plain text in its own
`lang`, the requester's decision and its confirmation event, and every ticket
event. Both pages only read: there are no buttons besides the filter form, no
polling, and no action endpoint. An outcome notice says whether a suggestion
was confirmed (`solved`, final) or is unconfirmed, pending, abandoned, failed,
skipped, or escalated. Tickets that are help desk work link to the staff view
(`/queue/{id}`); AI-stage and AI-solved records do not. Details:
[admin-submissions.md](admin-submissions.md).

## Admin audit log (`/admin/audit`)

The audit log for Admins, newest first in pages of 50, with filters for actor
(username), action, ticket number, request ID, and dates (inclusive UTC days)
kept in the address bar (`src/lib/audit.ts`; values the API would reject fall
back to no filter). Each row shows the time (UTC), the action identifier as it
is stored (identifiers are not translated), the actor with the role and team it
had at the time or the service name, what the event is about, the request ID,
and the metadata as plain JSON text behind a disclosure. Links in a row filter
by that actor, ticket, resource, or request; a ticket also links to its
submission. The page only reads. "Export as CSV" posts the current filters to
`POST /api/admin/audit/export` and saves the file in the browser; the server
bounds it and records the export. Details: [audit.md](audit.md).

## Admin data retention (`/admin/retention`)

Retention periods, the deletion preview, runs, and the personal data of one
account (`src/lib/retention.ts`). An empty period means "keep"; a typo is sent
as an out-of-range value so it can never silently mean "keep". "Preview
deletion" shows the server's counts for the periods as typed; editing a period
or saving clears it. A run uses the saved periods only and is bound to a
preview of them: the page asks to save and then to preview first, sends the
preview's token and clock with the confirmation, and the "Delete now" button
stays disabled until the Admin types `DELETE` (the API checks the same word;
it is not translated). Saving with automatic deletion on needs a preview of
the typed periods and the same word. If the stored periods changed meanwhile
(`retention_preview_stale`), nothing happens and the page reloads them. Export and anonymization of an account need its username typed, and the
anonymize button is only offered for a deactivated account. Ticket pages show a
notice when `content_removed_at` (or `ai.content_removed`) is set, a note
instead of previews for `removed_screenshots`, and no reopen button once the
content was removed. Details:
[retention.md](retention.md).

## Notifications

The shell's top bar links to `/notifications` with the unread count (`unread`
in the root layout data, fetched with the account and omitted when zero). The
page lists the in-app inbox newest first, with a portal link per entry, "Mark as
read", and "Load more". Text is already localized by the API, in the recipient's
account language. Notification preferences (email, in-app) are on `/profile`.
Opening a link while signed out goes through `/login?next=…` and back; the ticket
page then applies the current access rules. See [notifications.md](notifications.md).

## Accessibility

Keyboard operation, the axe scan, live regions, and the screen-reader checklist
are in [accessibility.md](accessibility.md). Shared controls
(`Field`, `Alert`, `Dialog`, `Table`) carry the labels, error summary, and
focus behaviour those checks rely on.
