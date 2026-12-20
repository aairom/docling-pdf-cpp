#!/usr/bin/env bash
# End-of-project cleanup: remove node_modules, .venv, __pycache__, runtime state and build output
# (rust/target, cpp/build, _source/build-native). The installed library in .local/ and output/ are kept.
# Usage: cleanup.sh [--dry-run]
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DRY=0; [ "${1:-}" = "--dry-run" ] && DRY=1

# Stop the app first if it is running.
[ -x "$ROOT/scripts/stop.sh" ] && [ "$DRY" -eq 0 ] && "$ROOT/scripts/stop.sh" || true

COUNT=0
while IFS= read -r p; do
  COUNT=$((COUNT+1))
  if [ "$DRY" -eq 1 ]; then echo "would remove: $p"; else rm -rf "$p"; echo "removed: $p"; fi
done < <({
  find "$ROOT" \( -name node_modules -o -name .venv -o -name __pycache__ -o -name .run \) \
    -prune -not -path "$ROOT/.git/*" -print
  for d in rust/target cpp/build _source/build-native _source/build-test; do
    [ -e "$ROOT/$d" ] && echo "$ROOT/$d"
  done
})
echo "Done ($COUNT item(s), dry-run=$DRY)"
