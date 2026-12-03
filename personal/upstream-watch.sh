#!/usr/bin/env bash
# Prints, one per line, the personal changes (personal/upstream-watch.tsv) whose markers appear in
# the official tree REF: the developers may have added the same thing.
# Usage: personal/upstream-watch.sh REF
set -euo pipefail
ref="$1"
list="$(dirname "$0")/upstream-watch.tsv"
while IFS=$'\t' read -r name pattern paths; do
  [ -z "${name// }" ] && continue
  case "$name" in \#*) continue ;; esac
  # shellcheck disable=SC2086 # paths are space-separated on purpose
  if git grep -q -i -E -e "$pattern" "$ref" -- $paths 2>/dev/null; then
    echo "$name"
  fi
done < "$list"
