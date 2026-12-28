#!/usr/bin/env bash
# Copyright (c) 2026 ROME VI and the ROME VI contributors.
# SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

# Prints the next release version of one product. The version in the project's files sets
# major.minor; the patch counts up from the newest <prefix><major>.<minor>.* tag, whichever of
# the given prefixes it has. Bump major or minor in the files to start a new series (its first
# release is that version itself). Every platform shares the count: a version can have one
# platform's build, or several.
# With PORTAL_PRODUCT set (launcher, client, server, build), the newest version of that product
# on the portal's Downloads counts too, so a release that was published but never tagged is
# never published again under the same version. PORTAL_API_ORIGIN defaults to
# https://api.romevi.net; an unreachable portal leaves the tags alone to decide.
# With COMMIT set, a version of this series that commit has already is kept: another try of a release
# that failed halfway. It has one when a tag names it, or (with PORTAL_RELEASE_TOKEN) when the portal
# lists a release made from it.
#   scripts/next-version.sh <current version> <tag prefix> [older prefix...]
#   e.g. PORTAL_PRODUCT=server scripts/next-version.sh 0.1.0 server-v v
set -euo pipefail
current="$1"
shift
series="${current%.*}"
published() {
  [ -n "${PORTAL_PRODUCT:-}" ] || return 0
  local list
  list=$(curl -fsS --max-time 20 "${PORTAL_API_ORIGIN:-https://api.romevi.net}/api/v1/downloads" 2>/dev/null) \
    && python3 -c 'import json, sys; [print(r["version"]) for r in json.load(sys.stdin) if r.get("product") == sys.argv[1]]' \
      "$PORTAL_PRODUCT" <<<"$list" 2>/dev/null \
    || echo "next-version: the portal's Downloads could not be read; the tags decide" >&2
}
from_commit() {
  [ -n "${COMMIT:-}" ] || return 0
  for prefix in "$@"; do git tag --points-at "$COMMIT" | sed -n "s/^$prefix//p"; done
  [ -n "${PORTAL_PRODUCT:-}" ] && [ -n "${PORTAL_RELEASE_TOKEN:-}" ] || return 0
  local list
  list=$(curl -fsS --max-time 20 --retry 3 -H "Authorization: Bearer $PORTAL_RELEASE_TOKEN" \
    "${PORTAL_API_ORIGIN:-https://api.romevi.net}/api/v1/releases?product=$PORTAL_PRODUCT") \
    || { echo "next-version: the portal's releases could not be read; not guessing a version" >&2; return 1; }
  python3 -c 'import json, sys; [print(r["version"]) for r in json.load(sys.stdin) if r.get("source") == sys.argv[1]]' "$COMMIT" <<<"$list"
}
kept=$(from_commit "$@")
kept=$(grep -E "^${series//./\\.}\.[0-9]+$" <<<"$kept" | sort -V | tail -n 1 || true)
if [ -n "$kept" ]; then
  echo "$kept"
  exit
fi
latest=$( { for prefix in "$@"; do git tag -l "$prefix$series.*" | sed "s/^$prefix//"; done; published; } \
  | grep -E "^${series//./\\.}\.[0-9]+$" | sort -V | tail -n 1 || true)
if [ -z "$latest" ]; then
  echo "$current"
else
  echo "$series.$(( ${latest##*.} + 1 ))"
fi
