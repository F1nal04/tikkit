#!/usr/bin/env bash
# Dependency advisories (RustSec via cargo-audit, GitHub advisories via bun audit).
# Policy and exceptions: docs/security-scanning.md.
#
#   advisories.sh full          every advisory in the checked-out tree fails
#   advisories.sh new <base>    only advisories the tree has and commit <base> does
#                               not have fail; the rest is printed as a warning
#
# A pull request is judged with `new`: an advisory published against a dependency
# that `main` already has is not the pull request's doing. `full` runs on `main`
# and on the schedule, where it is the repository's state that is being judged.
#
# Exit status: 0 nothing to report, 1 advisories found, 2 the scan itself failed.
set -euo pipefail

# JavaScript advisories that are accepted for now (docs/security-scanning.md).
BUN_IGNORE=(
  # picomatch <= 4.0.7 ReDoS, no fixed release: build and test tooling only.
  GHSA-fc5q-39xc-vjpf
)

mode=${1:-}
base=${2:-}
root=$(git rev-parse --show-toplevel)
cd "$root"
work=$(mktemp -d)
cleanup() {
  git worktree remove --force "$work/base" 2> /dev/null || true
  rm -rf "$work"
}
trap cleanup EXIT

# Prints "<id> <crate>" per RustSec vulnerability of a lockfile. The version is left
# out, so moving an affected crate to another affected release is not a new advisory.
# Exceptions come from .cargo/audit.toml of the checked-out tree. cargo-audit exits
# non-zero when it finds something, so success is judged by whether it produced a
# report; a missing report ends the script with status 2.
rust_ids() {
  cargo audit --json --file "$1" > "$work/rust.json" || true
  jq -er '.vulnerabilities.list' "$work/rust.json" > /dev/null \
    || { echo "cargo audit produced no report for $1" >&2; exit 2; }
  jq -r '.vulnerabilities.list[] | "\(.advisory.id) \(.package.name)"' \
    "$work/rust.json" | sort -u
}

# Prints "<GHSA id> <package> <severity>" per high or critical advisory of the Bun
# workspace in a directory.
js_ids() {
  (cd "$1" && bun audit --json) > "$work/js.json" || true
  jq -e 'type == "object"' "$work/js.json" > /dev/null \
    || { echo "bun audit produced no report for $1" >&2; exit 2; }
  jq -r --args '
      to_entries[] | .key as $package | .value[]
      | select(.severity == "high" or .severity == "critical")
      | (.url | split("/") | last) as $id
      | select($ARGS.positional | index($id) | not)
      | "\($id) \($package) \(.severity)"
    ' "${BUN_IGNORE[@]}" < "$work/js.json" | sort -u
}

report() { # title, file
  [ -s "$2" ] || return 0
  echo "$1"
  sed 's/^/  /' "$2"
}

rust_ids Cargo.lock > "$work/rust.head"
js_ids . > "$work/js.head"
cat "$work/rust.head" "$work/js.head" > "$work/head"

case $mode in
  full)
    if [ -s "$work/head" ]; then
      report "Advisories against the locked dependencies:" "$work/head"
      exit 1
    fi
    echo "No advisories against the locked dependencies."
    ;;
  new)
    [ -n "$base" ] || { echo "usage: advisories.sh new <base commit>" >&2; exit 2; }
    git worktree add --quiet --detach "$work/base" "$base"
    rust_ids "$work/base/Cargo.lock" > "$work/rust.base"
    js_ids "$work/base" > "$work/js.base"
    cat "$work/rust.base" "$work/js.base" | sort -u > "$work/base.ids"
    sort -u "$work/head" > "$work/head.ids"
    comm -13 "$work/base.ids" "$work/head.ids" > "$work/introduced"
    comm -12 "$work/base.ids" "$work/head.ids" > "$work/inherited"
    if [ -s "$work/inherited" ]; then
      report "Already on the base branch (not caused by this change; tracked by the scheduled run):" "$work/inherited"
      [ -z "${GITHUB_ACTIONS:-}" ] \
        || echo "::warning title=Advisories on the base branch::$(wc -l < "$work/inherited" | tr -d ' ') advisories exist on the base branch already; this change adds none of them."
    fi
    if [ -s "$work/introduced" ]; then
      report "Introduced by this change:" "$work/introduced"
      exit 1
    fi
    echo "This change introduces no advisories."
    ;;
  *)
    echo "usage: advisories.sh full | new <base commit>" >&2
    exit 2
    ;;
esac
