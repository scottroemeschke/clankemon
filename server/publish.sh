#!/usr/bin/env bash
# Publishes the server for counts, then the website, to Cloudflare. Only the maintainer runs this, by hand, except for --website and --counts.
#   server/publish.sh --check   build both, and publish nothing. It needs no account
#   server/publish.sh --website only the website, as it is in this folder. GitHub does that once the maintainer says yes
#   server/publish.sh --counts  only the server for the counts. GitHub does that too, but without the database: its key can't change that
#   server/publish.sh           publish both. Only from a tag such as v1.2.0, and never a prerelease
set -euo pipefail
cd "$(dirname "$0")"
export CF_SEND_TELEMETRY=false
say() { if [ -n "${GITHUB_ACTIONS:-}" ]; then echo "::notice::$1"; else echo "$1"; fi; }
# Not `pnpm cf`, which always runs in this folder, also for the website.
cf="$PWD/node_modules/.bin/cf"
# Pages that are already open still need the files from before, so those go online too.
website() {
  all=$(mktemp -d)
  trap 'rm -rf "$all"' EXIT
  website/with-old-files.sh "$all"
  (cd website && "$cf" deploy "$all" "$@")
}

if [ "${1:-}" = --check ]; then
  "$cf" deploy --dry-run --no-provision
  website --dry-run
  exit
fi

if [ "${1:-}" = --website ]; then
  version=$(git describe --exact-match --tags --match 'v*' 2> /dev/null) || version=$(git rev-parse --short HEAD)
  website --tag "$version"
  exit
fi

if [ "${1:-}" = --counts ]; then
  version=$(git describe --exact-match --tags --match 'v*' 2> /dev/null) || version=$(git rev-parse --short HEAD)
  [ -n "${GITHUB_ACTIONS:-}" ] || "$cf" d1 migrations apply "$(node database.ts)"
  "$cf" deploy --no-provision --tag "$version"
  [ -n "${GITHUB_ACTIONS:-}" ] || echo "If the database changed: gh variable set COUNTS_DATABASE --body $(basename "$(ls migrations/*.sql | sort | tail -n 1)") --repo scottroemeschke/clankemon"
  exit
fi

tag=$(git describe --exact-match --tags --match 'v*' 2> /dev/null) || { echo "Only a version is published, and this commit has no tag such as v1.2.0." >&2; exit 1; }
grep -qxF "version = \"${tag#v}\"" ../Cargo.toml || { echo "Cargo.toml has another version than $tag." >&2; exit 1; }
git merge-base --is-ancestor "$tag^{commit}" refs/remotes/origin/main || { echo "$tag isn't on main at GitHub." >&2; exit 1; }
[ -z "$(git status --porcelain)" ] || { echo "There are changes that aren't in $tag." >&2; exit 1; }
case $tag in *-*) say "$tag is a prerelease, so nothing goes to Cloudflare."; exit ;; esac

# The server first, so that it's there before the website says something about it.
database=$(node database.ts)
if [ "$database" = 00000000-0000-4000-8000-000000000000 ]; then
  say "The server for counts has no database yet, so it isn't published. See docs/program/releasing.md."
else
  "$cf" d1 migrations apply "$database"
  "$cf" deploy --no-provision --tag "$tag"
fi
website --tag "$tag"
