#!/usr/bin/env bash
# Copyright (c) 2026 ROME VI and the ROME VI contributors.
# SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

# Prints a product's newest release tag (for the patch notes' commit range), or nothing.
# With BELOW set to a version, the newest one below it: a second run of a release that was tagged
# already has the same notes as the first.
#   scripts/last-tag.sh <tag prefix> [older prefix...]
set -euo pipefail
for prefix in "$@"; do
  git tag -l "$prefix*" | sed "s/^$prefix//" | grep -E '^[0-9]+\.[0-9]+\.[0-9]+$' | sed "s/^/$prefix /" || true
done | sort -k2 -V | while read -r prefix version; do
  [ -z "${BELOW:-}" ] || { [ "$version" != "$BELOW" ] && [ "$(printf '%s\n' "$version" "$BELOW" | sort -V | head -n 1)" = "$version" ]; } || continue
  echo "$prefix $version"
done | tail -n 1 | tr -d ' '
