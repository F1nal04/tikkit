# Dependency and secret scanning

## Automation

- **Dependabot** (`.github/dependabot.yml`): weekly update PRs for Bun (root
  `bun.lock`), Cargo (the root workspace and `Cargo.lock`), and the GitHub
  Actions SHA pins. Updates are grouped like Bookr's: one group for the
  Svelte/Vite toolchain, one for everything else, and one for actions. Dependabot
  PRs run the same required `checks` job as human PRs.
- **`Security` workflow** (`.github/workflows/security.yml`) has two jobs. Both
  read advisories through `.github/scripts/advisories.sh` (`cargo audit` for
  RustSec against `Cargo.lock`, `bun audit` for JavaScript).
  - **`audit`** judges a change. On a pull request it compares the advisories of
    the merged tree with those of the base commit and fails only for the ones
    the change introduces (`advisories.sh new <base>`): a new or downgraded
    dependency with an advisory, or a removed exception. Advisories the base
    branch already has are listed in the log and as a warning annotation, and
    do not fail the pull request. On pull requests, pushes to `main`, and the
    schedule it also runs gitleaks over the git history in the PR or push
    range, with `--redact` so findings never print the secret. The default
    rules include AI provider keys (OpenAI, Anthropic, and others). Test
    fixtures are scanned like any other file. No license is needed because the
    repo belongs to a personal account. If it moves to an organization, add a
    free `GITLEAKS_LICENSE` secret, or replace the step with
    `docker run zricethezav/gitleaks git . --redact`.
  - **`advisories`** judges `main`. Every day at 05:00 UTC, after each push to
    `main`, and on manual dispatch it fails for every advisory against the
    locked dependencies (`advisories.sh full`). While there is one, it keeps a
    single issue labelled `dependency-advisories` open with the current list,
    and closes it on the first clean run. A newly published advisory therefore
    shows up as that issue (and as a Dependabot security update), not as a red
    check on unrelated pull requests.
  - Run the same checks locally with `.github/scripts/advisories.sh full` or
    `.github/scripts/advisories.sh new origin/main` (needs `cargo-audit`, `bun`,
    and `jq`).
- **GitHub settings**, enabled 2026-10-16 through the API: Dependabot alerts,
  Dependabot security updates, secret scanning, and push protection. The repo is
  public, so these are free.

## Severity policy

"Fail" below means the `advisories` job on `main`, and the `audit` job of a pull
request that introduces the advisory.

- JavaScript: high and critical advisories fail the workflow. Low and moderate
  ones are fixed through the normal weekly updates.
- Rust: every RustSec vulnerability fails the workflow. Most have no CVSS score,
  so there is nothing to filter on. Unmaintained and yanked crates only warn.
- Secrets: any finding fails the workflow. Rotate the credential first, then
  remove it from the code.

## Exceptions

An exception needs a GitHub issue that explains why the advisory doesn't apply
or can't be fixed yet, an owner, and a review date no more than three months
out. Remove the exception when the issue closes; on the review date either
remove it or confirm the reasoning and move the date.

- Rust: add the ID to `.cargo/audit.toml`, with the issue link as a comment:
  ```toml
  [advisories]
  ignore = ["RUSTSEC-2026-0000"] # https://github.com/F1nal04/tikkit/issues/N
  ```
- JavaScript: add the `GHSA-xxxx-xxxx-xxxx` ID to `BUN_IGNORE` in
  `.github/scripts/advisories.sh`, with the issue link in a comment.
- Secrets: for a confirmed false positive, add a `.gitleaks.toml` allowlist
  entry for that exact path or pattern, with the issue link. Never allowlist a
  whole fixture directory.

Current exceptions (verified 2026-11-18: `cargo audit` and
`bun audit --audit-level=high` report nothing else; owner for all three is the
repository maintainer, F1nal04; review by **2027-02-18** or at the first release
candidate, whichever comes first):

- `RUSTSEC-2023-0071` (`rsa` 0.9, Marvin timing attack, no fix released): locked
  only as an optional dependency of `sqlx-mysql` through `sqlx-macros-core`. It is
  never compiled for the Postgres-only API (`cargo tree -e all -i rsa --target all`
  is empty). Remove the exception when sqlx drops it from the lockfile or `rsa`
  publishes a fix. No tracking issue filed yet. Owner: F1nal04. Review: 2027-02-18.
- `RUSTSEC-2026-0459` (`libsqlite3-sys` 0.30, bundled SQLite CVE-2026-119375,
  fixed in 0.39 which sqlx 0.8 does not accept): locked only as an optional
  dependency of `sqlx-sqlite` through `sqlx-macros-core`. It is never compiled
  for the Postgres-only API (`cargo tree -e all -i libsqlite3-sys --target all`
  is empty). Remove the exception when sqlx drops it from the lockfile or
  accepts a fixed release. No tracking issue filed yet. Owner: F1nal04.
  Review: 2027-02-18.
- `GHSA-fc5q-39xc-vjpf` (`picomatch` <= 4.0.7, ReDoS through repeated extglobs,
  no fixed release): locked only through `vite`, `vitest`, and `svelte-check`
  (`tinyglobby`/`fdir`). It matches glob patterns from this repository's own
  configuration at build and test time and is not part of the production
  server. Remove the `BUN_IGNORE` entry in `.github/scripts/advisories.sh` when
  picomatch publishes a fix. No tracking issue filed yet. Owner: F1nal04.
  Review: 2027-02-18.
