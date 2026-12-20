#!/usr/bin/env bash
# Tests of the lifecycle scripts (run_demos.sh, start.sh, stop.sh, cleanup.sh).
# They need neither the library nor the network, and they never touch the real output/ folder.
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
FAILED=0
pass() { echo "  ok   - $1"; }
bad() { echo "  FAIL - $1"; FAILED=1; }
check() { # check DESCRIPTION EXIT-CODE
  if [ "$2" -eq 0 ]; then pass "$1"; else bad "$1"; fi
}

for s in run_demos start stop cleanup; do
  [ -x "$ROOT/scripts/$s.sh" ]; check "$s.sh is executable" $?
  bash -n "$ROOT/scripts/$s.sh"; check "$s.sh has valid syntax" $?
done

# run_demos.sh: help, usage errors, dry run
OUT="$("$ROOT/scripts/run_demos.sh" --help 2>&1)"; RC=$?
check "run_demos --help exits 0" "$RC"
echo "$OUT" | grep -q -- '--dry-run'; check "run_demos --help documents --dry-run" $?

OUT="$("$ROOT/scripts/run_demos.sh" --bogus 2>&1)"; RC=$?
[ "$RC" -eq 2 ]; check "run_demos unknown option exits 2" $?
echo "$OUT" | grep -q -- '--bogus'; check "run_demos names the unknown option" $?

OUT="$("$ROOT/scripts/run_demos.sh" --input 2>&1)"; RC=$?
[ "$RC" -eq 2 ]; check "run_demos --input without a value exits 2" $?

OUT="$("$ROOT/scripts/run_demos.sh" --dry-run --input some_in --out some_out 2>&1)"; RC=$?
check "run_demos --dry-run exits 0" "$RC"
echo "$OUT" | grep -q 'cpp/build/dpdf-demo demo --input some_in --out some_out'; check "dry run prints the C++ demo command" $?
echo "$OUT" | grep -q 'cargo run .*dpdf-demo -- demo'; check "dry run prints the Rust demo command" $?
OUT="$("$ROOT/scripts/run_demos.sh" --dry-run --cpp 2>&1)"
echo "$OUT" | grep -q 'cargo run'; [ $? -ne 0 ]; check "--cpp skips the Rust demo" $?
OUT="$("$ROOT/scripts/run_demos.sh" --dry-run --rust 2>&1)"
echo "$OUT" | grep -q 'cmake '; [ $? -ne 0 ]; check "--rust skips the C++ demo" $?

# start.sh refuses port 5000 on macOS (AirDrop)
if [ "$(uname -s)" = "Darwin" ]; then
  OUT="$(APP_PORT=5000 "$ROOT/scripts/start.sh" 2>&1)"; RC=$?
  [ "$RC" -ne 0 ]; check "start.sh refuses port 5000" $?
  echo "$OUT" | grep -q 'AirDrop'; check "start.sh explains why port 5000 is refused" $?
fi

# cleanup.sh --dry-run lists but removes nothing
mkdir -p "$ROOT/_source"
SCRATCH="$(mktemp -d 2>/dev/null || mktemp -d "$ROOT/_source/test-tmp.XXXXXX")"
[ -d "$SCRATCH" ] || { echo "  FAIL - cannot create a scratch folder"; exit 1; }
trap 'rm -rf "$SCRATCH"' EXIT
OUT="$("$ROOT/scripts/cleanup.sh" --dry-run 2>&1)"; RC=$?
check "cleanup --dry-run exits 0" "$RC"
echo "$OUT" | grep -q 'dry-run=1'; check "cleanup --dry-run reports a dry run" $?
echo "$OUT" | grep -q '^removed:'; [ $? -ne 0 ]; check "cleanup --dry-run removes nothing" $?
# the installed library is never part of the cleanup
echo "$OUT" | grep -q '/\.local'; [ $? -ne 0 ]; check "cleanup keeps the installed library (.local)" $?

# .env.example is sourced by the scripts, so it must load without running anything (a value with spaces needs quotes).
# The sandbox of some tools cannot read it: skip then, instead of failing.
if [ -r "$ROOT/.env.example" ] && head -c1 "$ROOT/.env.example" >/dev/null 2>&1; then
  OUT="$(bash -c 'set -eu; set -a; . "$1"; set +a' _ "$ROOT/.env.example" 2>&1)"; RC=$?
  check ".env.example can be sourced without errors" "$RC"
  echo "$OUT" | grep -q 'command not found'; [ $? -ne 0 ]; check ".env.example has no unquoted command-like values" $?
else
  echo "  skip - .env.example is not readable here"
fi

# stop.sh without a running server is a no-op
OUT="$("$ROOT/scripts/stop.sh" 2>&1)"; RC=$?
check "stop.sh exits 0 when nothing runs" "$RC"

[ "$FAILED" -eq 0 ]
