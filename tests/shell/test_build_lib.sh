#!/usr/bin/env bash
# Tests of scripts/build_lib.sh that need neither network nor the library.
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SCRIPT="$ROOT/scripts/build_lib.sh"
FAILED=0
pass() { echo "  ok   - $1"; }
bad() { echo "  FAIL - $1"; FAILED=1; }
check() { # check DESCRIPTION CONDITION-EXIT-CODE
  if [ "$2" -eq 0 ]; then pass "$1"; else bad "$1"; fi
}

[ -x "$SCRIPT" ] && check "build_lib.sh is executable" 0 || check "build_lib.sh is executable" 1

# --help exits 0 and prints the usage
OUT="$("$SCRIPT" --help 2>&1)"; RC=$?
check "--help exits 0" "$RC"
echo "$OUT" | grep -q -- '--dry-run'; check "--help documents --dry-run" $?

# unknown option exits 2 and names the option
OUT="$("$SCRIPT" --bogus 2>&1)"; RC=$?
[ "$RC" -eq 2 ]; check "unknown option exits 2" $?
echo "$OUT" | grep -q -- '--bogus'; check "unknown option is named in the message" $?

# dry run prints the cmake steps, exits 0 and writes nothing
# Scratch folder: the system temp dir, or a git-ignored folder in the project when that is not writable.
mkdir -p "$ROOT/_source"
TMP="$(mktemp -d 2>/dev/null || mktemp -d "$ROOT/_source/test-tmp.XXXXXX")"
[ -n "$TMP" ] && [ -d "$TMP" ] || { echo "  FAIL - cannot create a scratch folder"; exit 1; }
trap 'rm -rf "$TMP"' EXIT
OUT="$(DOCLING_PDF_PREFIX="$TMP/prefix" DOCLING_PDF_BUILD_DIR="$ROOT/_source/build-test" "$SCRIPT" --dry-run --skip-verify 2>&1)"; RC=$?
check "--dry-run exits 0" "$RC"
echo "$OUT" | grep -q 'cmake -S .* -DDOCLING_PDF_BUILD_PYTHON=OFF -DCMAKE_BUILD_TYPE=Release'; check "dry run prints the configure command" $?
echo "$OUT" | grep -q -- "--prefix $TMP/prefix"; check "dry run installs into the requested prefix" $?
[ ! -e "$TMP/prefix" ]; check "dry run does not create the prefix" $?

# a missing zip is a hard error without --dry-run (use an empty source dir so nothing is built)
OUT="$(DOCLING_PDF_ZIP="$TMP/missing.zip" DOCLING_PDF_SRC_DIR="$TMP/src" "$SCRIPT" 2>&1)"; RC=$?
[ "$RC" -eq 1 ]; check "missing zip exits 1" $?
echo "$OUT" | grep -q 'source zip not found'; check "missing zip is reported" $?

# --clean-build refuses a build folder outside the source folder
OUT="$(DOCLING_PDF_BUILD_DIR="$TMP/elsewhere" DOCLING_PDF_PREFIX="$TMP/p" "$SCRIPT" --dry-run --clean-build --skip-verify 2>&1)"; RC=$?
[ "$RC" -eq 1 ]; check "--clean-build refuses a foreign build folder" $?

exit "$FAILED"
