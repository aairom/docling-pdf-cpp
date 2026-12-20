#!/usr/bin/env bash
# Build (when needed) and run the C++ and the Rust demo on the PDFs of the input folder.
# When the input folder holds no PDF, the demos generate their own fixture PDFs.
#
#   scripts/run_demos.sh [--cpp | --rust] [--input DIR] [--out DIR] [--dry-run] [-h|--help]
#
# Results are written to output/ as YYYYmmdd_HHMMSS_<name>.<ext> (never overwritten).
# Exit : 0 ok, 1 build or run failure, 2 bad usage
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

usage() {
  cat <<'EOF'
Usage: scripts/run_demos.sh [options]

Runs `dpdf-demo demo` (JSON, CSV, PNG and HTML report for every PDF) with the C++ and the Rust
implementation. Needs the docling-pdf library in the install prefix (scripts/build_lib.sh).

Options:
  --cpp          run only the C++ demo
  --rust         run only the Rust demo
  --input DIR    input folder, read recursively (default: input)
  --out DIR      output folder (default: output)
  --dry-run      print the commands without running them
  -h, --help     show this help
EOF
}

RUN_CPP=1
RUN_RUST=1
INPUT="input"
OUT="output"
DRY_RUN=0
while [ $# -gt 0 ]; do
  case "$1" in
    --cpp) RUN_RUST=0 ;;
    --rust) RUN_CPP=0 ;;
    --input) [ $# -ge 2 ] || { echo "error: --input needs a folder" >&2; exit 2; }; INPUT="$2"; shift ;;
    --out) [ $# -ge 2 ] || { echo "error: --out needs a folder" >&2; exit 2; }; OUT="$2"; shift ;;
    --dry-run) DRY_RUN=1 ;;
    -h | --help) usage; exit 0 ;;
    *) echo "error: unknown option: $1" >&2; usage >&2; exit 2 ;;
  esac
  shift
done

# Configuration: environment first, then .env, then the documented defaults.
# Load .env, but a variable that is already set in the environment wins over the file.
load_env() {
  local v kv
  local keep=()
  for v in "$@"; do
    if [ -n "${!v+x}" ]; then keep+=("$v=${!v}"); fi
  done
  if [ -f .env ]; then set -a; . ./.env; set +a; fi
  for kv in ${keep[@]+"${keep[@]}"}; do export "${kv%%=*}=${kv#*=}"; done
}
load_env DOCLING_PDF_PREFIX DOCLING_PDF_LIB_DIR DPDF_THREADS
abs() { case "$1" in /*) printf '%s' "$1" ;; *) printf '%s/%s' "$ROOT" "$1" ;; esac; }
PREFIX="$(abs "${DOCLING_PDF_PREFIX:-.local}")"
export DOCLING_PDF_LIB_DIR="${DOCLING_PDF_LIB_DIR:-$PREFIX/lib}"
case "$DOCLING_PDF_LIB_DIR" in /*) ;; *) DOCLING_PDF_LIB_DIR="$ROOT/$DOCLING_PDF_LIB_DIR"; export DOCLING_PDF_LIB_DIR ;; esac
for tool in "$([ "$RUN_CPP" -eq 1 ] && echo cmake)" "$([ "$RUN_RUST" -eq 1 ] && echo cargo)"; do
  [ -z "$tool" ] || command -v "$tool" >/dev/null 2>&1 || { echo "error: $tool is required but not on PATH" >&2; exit 1; }
done

say() { printf '== %s\n' "$*"; }
run() {
  printf '+ %s\n' "$*"
  if [ "$DRY_RUN" -eq 0 ]; then "$@"; fi
}

if [ "$DRY_RUN" -eq 0 ] && ! ls "$PREFIX"/lib/libdocling_pdf* >/dev/null 2>&1; then
  echo "error: docling-pdf is not installed in $PREFIX (run scripts/build_lib.sh)" >&2
  exit 1
fi

if [ "$RUN_CPP" -eq 1 ]; then
  say "C++ demo"
  run cmake -S cpp -B cpp/build -DCMAKE_BUILD_TYPE=Release "-DCMAKE_PREFIX_PATH=$PREFIX" -DDPDF_WITH_LIBRARY=ON
  run cmake --build cpp/build --parallel
  run cpp/build/dpdf-demo demo --input "$INPUT" --out "$OUT"
fi

if [ "$RUN_RUST" -eq 1 ]; then
  say "Rust demo"
  # The C++ and the Rust demo write the same file names: a different second keeps the timestamps apart.
  [ "$RUN_CPP" -eq 1 ] && [ "$DRY_RUN" -eq 0 ] && sleep 1
  run cargo run --quiet --manifest-path rust/Cargo.toml -p dpdf-demo -- demo --input "$(abs "$INPUT")" --out "$(abs "$OUT")"
fi

# Refresh the landing page of the local viewer (scripts/start.sh) for the folder that was written.
if [ "$DRY_RUN" -eq 0 ]; then run "$ROOT/scripts/make_index.sh" "$OUT"; else run scripts/make_index.sh "$OUT"; fi

say "done: results are in $OUT"
