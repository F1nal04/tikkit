# Database schema

PostgreSQL **19** is the supported server (pinned as `postgres:19.0-bookworm` in
`docker-compose.dev.yml`, CI and `docker-compose.prod.example.yml`). Access is through `sqlx` with runtime-checked
queries; no `DATABASE_URL` is needed at compile time.

Migrations live in `apps/api/migrations/` as `NNNN_description.sql`, are
embedded in the API binary, and run automatically at startup (and in tests).
Never edit an applied migration; add a new file. The API refuses to start if the
database has a migration this build does not know (newer schema), a modified
migration (checksum mismatch), or a failed one (dirty state).

All timestamps are `timestamptz` and stored in UTC. Primary keys are UUIDs;
tickets also have an immutable `reference` number for people.

## Stable identifiers

These values are machine identifiers. They never change with the interface
language; translations map them to display text.

- `accounts.role`: `user`, `operator`, `specialist`, `team_lead`, `admin`
- `accounts.language`: `en`, `de`
- `tickets.status`: `draft`, `ai_processing`, `awaiting_ai_decision`, `queued`,
  `in_progress`, `waiting_for_requester`, `awaiting_confirmation`, `closed`,
  `cancelled`, `ai_solved`
- `ticket_events.event_type` for status transitions: `submit`,
  `ai_suggestion_ready`, `ai_failed`, `skip_ai`, `ai_solved`, `ai_not_solved`,
  `start_work`, `request_information`, `requester_responded`,
  `propose_resolution`, `accept_resolution`, `reject_resolution`,
  `confirmation_timeout`, `reopen`, `cancel` (see [lifecycle.md](lifecycle.md));
  `priority_changed` (no status columns; payload holds previous/new priority ID and name);
  `assignment_changed` (no status columns; payload `action`: `dispatch`,
  `return_to_general`, `claim`, `assign`, `unassign`, with `previous_team_id`,
  `team_id`, `previous_assignee_account_id`, `assignee_account_id`; membership
  clean-ups carry `reason` instead of `action`, see [queues.md](queues.md));
  queue entry `payload.route`: `ai`, `ai_disabled`, `category_exempt`,
  `requester_skip`, `ai_failed`, `not_solved`
- `tickets.resolution_source`: `ai`, `operator`; `tickets.closure_reason`:
  `requester_confirmed`, `confirmation_timeout`
- `ticket_messages.kind`: `public_reply`, `internal_note`
- `attachments.mime_type`: `image/png`, `image/jpeg`, `image/webp`
- `team_membership_history.action`: `joined`, `left`
- `audit_events.event_type`: `setup_completed`, `login_succeeded`,
  `login_failed`, `logout`, `password_changed`, `session_revoked`,
  `invitation_created`, `invitation_revoked`, `invitation_accepted`,
  `recovery_requested`, `recovery_completed`, `profile_updated`,
  `account_deactivated`, `account_reactivated`, `smtp_configured`,
  `smtp_updated`, `smtp_removed`, `smtp_tested`, `ai_settings_updated`,
  `ai_credential_set`, `ai_credential_removed`, `ai_connection_tested`,
  `ai_limits_updated`, `ai_usage_purged` (system actor), `notifications_retried`, `catalog_item_created`,
  `catalog_item_updated`, `catalog_reordered` (metadata `kind`: `category`,
  `priority`, `intake_field`)
- `intake_fields.kind`: `text`, `select`
- `invitations.role`: an `account_role`; `invitations.language`: `en`, `de`

## Invariants enforced by the database

Rust validates and authorizes first; these constraints are the backstop.

- `accounts.username_normalized` (`lower(normalize(btrim(username), NFKC))`)
  is unique, so `Alice`/`alice` and precomposed/decomposed `José` collide.
  Usernames may not contain whitespace or control characters (checked after
  NFKC folding). `email` is not unique. Account IDs cannot be updated.
- `team_memberships.account_id` is the primary key: one team per account.
- Role rules are declarative, so they hold under any isolation level: members
  and leads carry a copy of the account's role (and leads its `is_active`) via
  foreign keys to `accounts (id, role[, is_active])` with `ON UPDATE CASCADE`.
  A role or activation change cascades into those rows, where CHECKs reject it:
  `team_memberships.role NOT IN ('admin', 'user')`, `teams.lead_role = 'team_lead'`, and an
  active team's lead must be active. Foreign-key row locks make a concurrent
  role change and membership/appointment conflict instead of both committing.
  Insert memberships with the account's current role
  (`INSERT ... SELECT id, role, $team FROM accounts WHERE id = $account`).
- `teams.lead_account_id` is unique (one team per lead) and a deferred foreign
  key to `team_memberships (account_id, team_id)`, so the lead is a member of
  that same team. `lead_account_id`, `lead_role` and `lead_active` are NULL
  together (`MATCH FULL`), which only an archived team may do.
- So: admins and users can be neither members nor leads; members cannot be promoted to
  admin; a current lead cannot be demoted or deactivated. These surface as
  `23514`/`23503`; `ApiError` maps the lead checks (`teams_lead_role_check`,
  `teams_active_lead_active`) to `409 active_team_lead`.
- Team creation is atomic: insert the team (with its lead) and the lead's
  membership in one transaction; the deferred key is checked at commit.
- Ticket assignees are members of the ticket's team (deferred composite key)
  and never the requester.
- At least one active Admin remains: a trigger rejects demoting, deactivating,
  or deleting the last one (constraint `last_active_admin`, `23514`), serialized
  by an advisory lock so concurrent changes cannot both pass (see
  [authorization.md](authorization.md)). Do not lock Admin rows `FOR UPDATE`
  before changing `role`/`is_active`; let the statement take the advisory lock
  first, or concurrent changes can deadlock (`40P01`, mapped to `409 conflict`).
- Team members are staff: `team_memberships_role_staff` rejects `user` and
  `admin` roles, so demoting a member to User requires leaving the team first.
- `organization` has exactly one row (`id boolean PRIMARY KEY CHECK (id)`);
  `setup_completed_at` closes first-admin setup.
- `sessions.token_hash` (SHA-256 of the cookie token) is unique; tokens are never stored.
  The same holds for `invitations.token_hash` and `password_resets.token_hash`.
- An invitation is accepted (`accepted_at` and the created `account_id`, unique,
  set together) or revoked, never both.
- `smtp_connection` has at most one row (`id boolean PRIMARY KEY CHECK (id)`).
  `security` is `starttls` or `implicit_tls`. `username_ciphertext` and
  `password_ciphertext` are AES-256-GCM (12-byte nonce, then ciphertext and
  tag), never the plaintext credentials.
  `last_delivery_error` and `last_test_error` store a stable error code only.
- `smtp_deliveries.idempotency_key` records a successful send. A later delivery
  with the same key does not send again. The row holds no message body, address,
  or credential. The table is append-only.
- Catalog rows (`categories`, `priorities`, `intake_fields`,
  `intake_field_choices`) are archived (`archived_at`), never deleted, so
  tickets and snapshots keep resolving their IDs. Category and priority names
  are unique (case-insensitive, trimmed) among active rows only. Only `select`
  fields may set `allow_other`.
- Ticket lifecycle (`0008_ticket_lifecycle.sql`): `confirmation_deadline` is
  set exactly while `awaiting_confirmation`; `resolution_source` and
  `closure_reason` are set exactly on `closed` (`operator`) and `ai_solved`
  (`ai`, `requester_confirmed`); drafts, AI-stage, and AI-solved tickets have no
  team. A trigger rejects (`23001`) changing the requester, editing subject,
  description, or category or returning to `draft` after submission, and any
  status, team, or assignee change of an `ai_solved` or `cancelled` ticket.
  Status changes go through `lifecycle::transition` only.
- `ticket_events`, `team_membership_history`, and `audit_events` are append-only: UPDATE,
  DELETE and TRUNCATE raise `restrict_violation`. Membership history is written
  by trigger on join, leave, and team change. Audit events have two explicit
  exceptions, `audit_retention_purge` and `audit_anonymize_account`
  ([Audit events](#audit-events)). Messages and ticket events have one guarded
  retention path each, and attached screenshots, AI attempts, and submitted
  intake likewise ([Data retention](#data-retention)).

## Admin management (0005)

Migration `0005_admin_management.sql` extends the existing singleton `organization`
with `name` (default `Tikkit`), `timezone` (default `UTC`), `default_language`
(`en`/`de`, default `en`), `allow_reopening` (false),
`requester_cancellation_policy` (`anytime_while_open` by default,
`before_work_starts`, or `disabled`), `resolution_confirmation_hours` (positive
integer, default 168), and `allow_requester_ai_skip` (false). There are no
credentials or AI enablement fields here. Timezone names are validated against
PostgreSQL's `pg_timezone_names` and limited to `UTC` or standard IANA area names; storage timestamps stay UTC.

`accounts.expertise` is nullable, bounded to 120 characters, descriptive Specialist
metadata. The management API clears it when changing to another role. Neither it
nor the Team Lead title grants additional team scope.

Admin account/team edits take the existing `tikkit.active_admins` transaction
advisory lock before row locks, then recheck the actor's current Admin status.
The existing FK/check constraints remain the final backstop. Replacing a lead is
one transaction; the former lead remains a member without leadership. A lead
cannot transfer, leave, deactivate or change role until replaced or archived.
Archiving clears leadership, all memberships and individual assignments;
restoring requires an eligible active Team Lead and appoints them atomically.
Leaving a team or deactivating an assignee clears affected assignments and appends
`ticket_events.assignment_changed` with the Admin actor, previous assignee and
reason. Tickets, messages, membership history and account IDs remain intact.

Additional attributable append-only audit event types are `account_updated`
(role/expertise before/after), `team_created`, `team_updated` (including leadership
and archival), `team_membership_changed` (old/new team IDs), and
`organization_settings_updated` (before/after policy). Invitation reissue appends
`invitation_revoked` with reason `reissued` and `invitation_created` atomically;
neither event contains the link or token.

## Ticket catalog

Admins manage categories (with the "Skip AI automatically" flag `skip_ai`,
default off), priority levels, and conditional intake fields
(`apps/api/src/catalog.rs`, migration `0007_ticket_catalog.sql`). Every
category uses the one shared base form; a field is shown while one of its
categories (`intake_field_categories`) is selected. `select` fields have
choices with stable IDs and optionally a free-text alternative (`allow_other`).
This is deliberately not a form builder: no nesting, no field-to-field rules,
and a category never selects a team.

`GET /api/catalog` serves the active catalog to the ticket form;
`GET /api/catalog/all` includes archived rows for Admins.
`catalog::validate_intake` is what ticket submission must call: it rejects
unknown/archived category, priority, and choice IDs and unknown field IDs,
enforces required visible fields, drops answers to hidden or archived fields,
and returns an `IntakeSnapshot` (names, labels, `skip_ai`, answers) for the
ticket to store, so later catalog edits never rewrite submitted tickets.

## Drafts and immutable submission

Migration `0009_ticket_submission.sql` adds:

- `ticket_drafts`: private incomplete JSON input, owner account ID, monotonic
  version, timestamps, and a unique optional `submitted_ticket_id`. Input is
  present exactly while unsubmitted; successful submission replaces it with a
  tombstone. An owner index supports bounded pagination. Drafts are retained
  until explicit owner deletion or submission, or the Admin-set draft period
  ([Data retention](#data-retention); not set by default).
- `tickets.intake_snapshot`: immutable original subject/description, catalog
  `IntakeSnapshot` (including original priority and visible answers), and
  screenshot IDs (attached rows in `screenshots`). Nullable for pre-existing records;
  the new submission service always sets it. `tickets_intake_snapshot_immutable`
  rejects updates after submission (`23001`). Effective `priority_id` remains
  separate so staff priority changes cannot rewrite the original selection.
- `ticket_submission_keys`: append-only receipts keyed by
  `(requester_account_id, idempotency_key)`, SHA-256 request fingerprint, unique
  ticket ID, and original submitted status. Retained for the ticket lifetime;
  UPDATE/DELETE/TRUNCATE are rejected. Atomic with the ticket and transition.
- Audit events `draft_created`, `draft_updated`, `draft_deleted` contain only
  draft ID/version, attributable to the owning account. Submission uses the
  existing immutable `submit` transition event, not a second routing event.

See [submission.md](submission.md) for endpoints, concurrency, retention and
backup deletion limits. No new configuration variables are needed.

## Screenshots

Migration `0010_screenshots.sql` adds `screenshots`: metadata of validated,
re-encoded images whose bytes are `SCREENSHOT_DIR/<id>`. Uploader account ID,
optional `ticket_id` (NULL while pending, set once by `screenshots::attach`
together with `attached_at`), normalized filename, stored `content_type`
(`image/png`, `image/jpeg`, `image/webp`), stored size and dimensions,
`created_at`, and `touched_at` (upload or last draft save, the orphan-expiry
clock). `screenshots_frozen` rejects any update or delete of an attached row
and any change of a pending row's content columns (`23001`). Partial indexes
cover ticket lookup and per-account pending uploads. Audit events
`screenshot_uploaded`, `screenshot_deleted`, `screenshots_expired` carry IDs,
type, and size only. See [screenshots.md](screenshots.md).

## Operator queues

Migration `0011_operator_queues.sql` adds the partial index
`tickets_open_work_idx (created_at, id)` over tickets in an open human-work status
(`queued`, `in_progress`, `waiting_for_requester`, `awaiting_confirmation`). No
new columns: queue membership is derived from `status`, `team_id`, and
`assignee_account_id` (see [queues.md](queues.md)).

## Conversations

Migration `0012_ticket_messages.sql` extends the existing `ticket_messages`
table (it does not duplicate it): immutable identity `sequence` for stable
per-ticket commit ordering (internal; never returned by the API), server-derived `author_kind` (`requester`,
`staff`), optional UUID `idempotency_key` and SHA-256 `request_hash` (null only
for legacy rows). `(ticket_id, author_account_id, idempotency_key)` is unique.
Bodies are nonempty plain text, at most 10,000 characters; internal notes have
staff authors. UPDATE/DELETE/TRUNCATE are rejected (`23001`). Full and
public-only `(ticket_id, sequence)` indexes support bounded ascending pages.

`screenshots.message_id` is null for intake/pending uploads, otherwise bound
once during attachment with a composite `(message_id, ticket_id)` foreign key
to `ticket_messages`. The existing screenshot freeze trigger protects this
association. Note screenshots require staff-only message access on every read.

Send events `public_reply_added` and `internal_note_added` in `ticket_events`
record the actor and `{message_id}` only, without content or screenshot IDs;
they have no status columns. Requester transition history never includes
these events. See [conversations.md](conversations.md) for endpoints,
authorization, rendering, ordering, retries, and notification integration.

## Search and saved views

Migration `0017_search_saved_views.sql` enables `pg_trgm` (a trusted extension:
the database owner can create it; the official `postgres` image ships it) and adds
GIN trigram indexes for staff search ([queues.md](queues.md#search)):
`tickets_search_trgm_idx` over `subject || ' ' || description || ' ' ||
coalesce(intake_snapshot #>> '{catalog,category_name}', '')` (all frozen after
submission), `accounts_search_trgm_idx` over `username || ' ' || display_name`, and
`ticket_messages_body_trgm_idx` over `body`. Reference lookups use the existing
unique `tickets_reference_key`.

`saved_views`: owner account (`ON DELETE CASCADE`), `name` (1-80 characters,
trimmed, unique per owner), `filters` (a JSON object of `GET /api/queue`
parameters, see [queues.md](queues.md#saved-views)), `created_at`. Views store
filters, never ticket IDs or results.

## Notifications

Migration `0018_notifications.sql` adds `accounts.notify_email` /
`notify_in_app` (default true), `notification_outbox` (content-free jobs: event,
account, `audience` `requester`/`staff`, `channel` `email`/`in_app`, `status`
`pending`/`sent`/`suppressed`/`failed`, `attempts`, `available_at`, safe
`last_error`; unique `(source_key, channel)`), and `notifications` (the in-app
inbox, one row per delivered in-app job, with `read_at`). An `AFTER INSERT`
trigger on `ticket_events` fills the outbox in the event writer's transaction.
Behavior, recipients, and retries: [notifications.md](notifications.md). No new
configuration variables.

## AI configuration

Migration `0019_ai_configuration.sql`. Behavior: [ai-configuration.md](ai-configuration.md).

- `ai_settings` has exactly one row (`id boolean PRIMARY KEY CHECK (id)`,
  inserted by the migration): `enabled` (default false), `provider` (`openai`,
  `gemini`, `anthropic`, or NULL), `model` (up to 100 characters; the API only
  stores models from the adapters' supported table), and the last connection test: `connection_status` (`untested`,
  `ok`, `failed`), `connection_error` (a stable code, set exactly when `failed`),
  `connection_tested_at`. `enabled` requires a provider and a model.
- `ai_credentials` has at most one row per provider (`provider` is the primary
  key). `key_ciphertext` is AES-256-GCM (12-byte nonce, then ciphertext and tag)
  under `ENCRYPTION_KEY` with the provider name as associated data, never the
  plaintext key. `key_hint` is the last four characters of a long key or empty;
  `set_at` and `set_by` record who stored it.
- "Allow requester to skip AI" stays `organization.allow_requester_ai_skip`.

## AI usage safeguards

Migration `0021_ai_usage_safeguards.sql` (0020 is intentionally unused).
Behavior: [ai-usage.md](ai-usage.md).

- `ai_limits` has exactly one row (inserted by the migration): `window_hours`,
  the four budgets `org_request_limit`, `user_request_limit`, `org_token_limit`,
  `user_token_limit` (NULL means unlimited), `max_concurrency`,
  `concurrency_wait_seconds`, `breaker_failure_threshold`,
  `breaker_cooldown_seconds`, and `retention_days`. Every column has a range
  check, and `retention_days * 24 >= window_hours`. Admission locks this row
  `FOR UPDATE`, which serializes all admissions.
- `ai_usage` has one row per guarded provider call or refusal: `account_id`
  (the requester), `provider`, `model`, `image_count`, `status` (`reserved`,
  `succeeded`, `failed`, `refused`), `outcome` (stable code, set exactly for
  `failed` and `refused`), `http_status`, `provider_code`, the token counts
  `input_tokens` / `output_tokens` / `total_tokens` exactly as reported by the
  provider (NULL: not reported), `budget_tokens` with `budget_basis`
  (`estimated`, `reported`, `none`), `breaker_probe`, `started_at`,
  `finished_at`, and `lease_expires_at` (set exactly while `reserved`). It
  holds no ticket reference and no content. Indexes: `started_at`,
  `(account_id, started_at)`, and a partial index on reserved rows.
- `ai_circuit` has at most one row per provider: `consecutive_failures`,
  `open_until` / `opened_at` (set while open), and `probe_expires_at` (the
  half-open probe in flight). No row means closed.

## AI attempts

Migration `0022_ai_attempts.sql`. Behavior: [ai-attempts.md](ai-attempts.md).

- `ai_attempts` has at most one row per ticket (`ticket_id` is unique): `state`
  (`processing`, `suggestion_ready`, `handed_off`, `cancelled`), `outcome`
  (stable code, set exactly for `handed_off` and `cancelled`), `language`
  (`en`/`de`, the requester's language at submission), `input` (the minimized
  intake snapshot as JSON: category, subject, description, visible answers,
  and the intake screenshots with their SHA-256), the configuration it was
  created under (`provider`, `model`, `credential_set_at`), the suggestion
  (`explanation`, `steps` as a JSON array, set exactly for `suggestion_ready`),
  `usage_id` (the guarded call in `ai_usage`, `ON DELETE SET NULL`),
  `created_at`, `deadline_at`, the worker lease (`claimed_until`, `claims`),
  and `finished_at` (set exactly when not `processing`).
- A trigger keeps the history immutable: `id`, `ticket_id`, `language`,
  `input`, `provider`, `model`, `credential_set_at`, `created_at`, and
  `deadline_at` never change; a row that left `processing` never changes again
  (only `usage_id` may become NULL); rows cannot be deleted
  (`restrict_violation`).
- Indexes: a partial index on `processing` attempts by `created_at`, and
  `tickets_ai_processing_idx` on `tickets (created_at)` for status
  `ai_processing` (the deadline sweep).

## AI decisions

Migration `0023_ai_decisions.sql`. Behavior: [ai-decisions.md](ai-decisions.md).

- No new table. The requester's decision is the `ai_solved` or `ai_not_solved`
  row in `ticket_events`: actor = requester, `created_at` = decision time,
  `payload.attempt_id` = the `ai_attempts` row it answered. `skip_ai` events
  carry `payload.attempt_id` too.
- `ticket_events_one_ai_decision`: unique partial index on `ticket_id` for
  `event_type IN ('ai_solved', 'ai_not_solved')`. A ticket has at most one
  decision.
- `ticket_events_ai_outcome_idx`: partial index on `created_at` for the AI
  outcome events (`ai_solved`, `ai_not_solved`, `skip_ai`, `ai_failed`), for
  the Admin statistics.
- `check_ticket_update()` (the `tickets_lifecycle_guard` trigger of migration
  `0008`) is replaced with one more rule: a row whose status is `ai_solved`
  cannot change in any column (`restrict_violation`).

## Admin submission view

Migration `0024_admin_submissions.sql`. Behavior:
[admin-submissions.md](admin-submissions.md).

- No new table or column. `tickets_submitted_idx` is a partial index on
  `tickets (created_at, id)` for every status but `draft`: the newest-first
  order and cursor of `GET /api/admin/submissions`.

## Operational request correlation

Migration `0025_request_correlation.sql` adds nullable `ticket_events.request_id`
(UUID). Event writers bind the current request or job correlation ID when
available. The AI worker and sweeper read the originating submission event,
the notification outbox reads its source event, and auto-close reads the latest
proposal event under the ticket lock. Legacy events retain NULL. Request IDs
are operational metadata and are not returned in ticket event API payloads.

## Audit events

Migration `0026_audit_events.sql`. Behavior and the list of actions:
[audit.md](audit.md).

- `audit_events` gains `request_id` (UUID, the same correlation ID and type as
  `ticket_events.request_id` of migration `0025`: the request that wrote the
  event, or the originating request of the job that wrote it; NULL only where
  no correlation ID exists), the actor snapshot `actor_username`, `actor_role`, `actor_team_id`,
  `actor_service` (the named identity when no account acts),
  `subject_username`, `resource_type`, `resource_id`, and `ticket_id` (no
  foreign keys on team or ticket: history outlives them).
  `audit_events_actor_identity` requires exactly one of `actor_account_id` and
  `actor_service`.
- `audit_events_fill` (`BEFORE INSERT`) fills the actor snapshot from
  `accounts` and `team_memberships`, the subject's username, and the resource
  (`audit_resource_of(event_type, subject, metadata)`).
- `ticket_events_audit` (`AFTER INSERT ON ticket_events`) writes the mirror
  event `ticket_<event_type>` in the same transaction, with
  `audit_ticket_metadata(event)`: an allow-list of payload keys, the statuses,
  and per-event additions, and copies the ticket event's `request_id`. Background ticket events get their service from
  `audit_ticket_service`.
- `audit_events_guard` replaces the UPDATE/DELETE guard: both raise
  `restrict_violation`, except the one DELETE inside
  `audit_retention_purge(cutoff, admin)` and the one UPDATE inside
  `audit_anonymize_account(account, admin)`, recognised by the call stack
  (`PG_CONTEXT`) and re-checked per row (only events older than
  `audit_retention_floor()`, 30 days, and never `audit_retention_purged`; only
  username snapshots to NULL and the `ip` metadata key). `admin` must be an
  active Admin account or NULL (`audit_require_admin`). Both functions append
  their own event. TRUNCATE stays rejected. The limit of this guard (the
  owning role can run DDL) is described in
  [audit.md](audit.md#append-only-retention-and-anonymization).
- Indexes: `(actor_account_id, created_at, id)`, `(event_type, created_at, id)`,
  `(ticket_id, created_at, id)`, `(resource_type, resource_id, created_at, id)`,
  and `request_id`, besides the existing `(created_at, id)`.
- Additional `audit_events.event_type` values: `ticket_*` (one per ticket event
  type), `ai_solved_change_denied`, `ticket_reopen_denied`,
  `ticket_cancel_denied`, `invitation_rejected`, `setup_rejected`,
  `audit_exported`, `audit_retention_purged`, `audit_account_anonymized`.

## Data retention

Migration `0028_data_retention.sql`. Behavior: [retention.md](retention.md).

- `retention_settings` has exactly one row (inserted by the migration):
  `draft_days`, `screenshot_days`, `ai_content_days`, `ticket_content_days`
  (each NULL or 1 to 3,650), `audit_days` (NULL or 30 to 3,650), `automatic`
  (default false), `version` (bumped by every save; previews are bound to
  it), `updated_at`, `updated_by`. NULL means keep; every period starts NULL.
- `retention_runs`: one application of the policy. `requested_by` (NULL for an
  automatic run), `request_id`, `state` (`pending`, `completed`), `as_of` (the
  clock), a snapshot of the five periods, `counts` (JSON: `drafts`,
  `screenshots`, `ai_content`, `ticket_content`, `audit_events`),
  `attempts` and `next_attempt_at` (the backoff while expired rows are held
  by other transactions), `created_at`, `finished_at` (set exactly when
  `completed`). A unique partial index allows one `pending` run.
  `retention_runs_guard`: `as_of` is never in the future, a run starts
  `pending` with empty counts, its snapshot never changes, a completed run
  never changes, and runs are never deleted. `retention_runs_audit` writes
  `retention_run_started` on insert and `retention_run_completed` on
  completion.
- `tickets.content_purged_at`, `ai_attempts.content_purged_at`: set when
  retention removed the content. They change only on the retention path.
- `accounts.anonymized_at`, with `accounts_anonymized_inactive`: an anonymized
  account is never active. `accounts_username_reserved` (`NOT VALID`): only an
  anonymized account has a username starting with `anonymized-`.
- `screenshot_files_lock_key()`: the advisory lock key a backup holds to defer
  file deletions ([retention.md](retention.md#backups)).
- `retention_marker()` is `—`, the text that replaces removed content.
  `ticket_final_at(tickets)` is when a ticket reached its current status (the
  latest event with that `to_status`, else `updated_at`): the retention clock.
- `retention_redact_payload(jsonb)` sets the free-text keys of a ticket event
  payload (`reason`, `summary`) to the marker.
- `retention_delete_screenshots(ticket, run, account)`,
  `retention_purge_ai(ticket, run, account)`,
  `retention_purge_ticket(ticket, run, account)` are the only ways past the
  immutability triggers. Each calls `retention_ticket_due(ticket, category,
  run, account)` first: it locks the ticket and requires a pending run whose
  snapshot has a period for the category and for whose clock the ticket has
  expired now, or the ticket's anonymized requester; otherwise `42501` or no
  change. `retention_done()` adds the removal to the run's counts or writes
  `retention_account_content_removed`. `check_ticket_update()`, `check_intake_snapshot()`,
  `check_screenshot_frozen()`, and `check_ai_attempt_change()` are replaced,
  and `ticket_messages` / `ticket_events` get their own guards
  (`check_ticket_message_change()`, `check_ticket_event_change()`) instead of
  the shared `reject_mutation()`. Each recognises the one statement inside its
  function by the call stack (`retention_path()`, `PG_CONTEXT`) and rechecks
  the row: a ticket in a final status, content columns only, the marker only.
  Everything else still raises `restrict_violation`.
- `tickets_final_idx`: partial index on tickets in a final status.
- `audit_resource_of()` gains the resource type `retention` for
  `retention_*` events.
- `audit_events_guard()`, `audit_retention_purge()`, and
  `audit_anonymize_account()` of migration `0026` are replaced:
  `audit_retention_purge(cutoff, admin, max_rows)` is the batched purge (the
  two-argument form calls it), anonymization also removes `from_expertise` /
  `to_expertise` from events about the account, and
  `audit_redact_ticket_text(ticket)` is a third guarded path
  ([audit.md](audit.md#append-only-retention-and-anonymization)).
- Additional `audit_events.event_type` values: `retention_settings_updated`,
  `retention_run_started`, `retention_run_completed`,
  `personal_data_exported`, `account_anonymized`,
  `retention_account_content_removed`, `audit_ticket_text_redacted`.
