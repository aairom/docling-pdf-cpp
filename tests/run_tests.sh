#!/usr/bin/env bash
# Single entry point of the test-gate skill for this project.
#   1. shell tests of the scripts and Python tests of the viewer server (always)
#   2. C++ tests                             (always; library-linked tests only when .local/ is built)
#   3. Rust tests                            (always; library-linked tests only when .local/ is built)
# Exit 0 when everything that ran passed, 1 otherwise.
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

# Load optional local configuration (.env is git-ignored; .env.example documents it).
if [ -f .env ]; then set -a; . ./.env; set +a; fi
PREFIX="${DOCLING_PDF_PREFIX:-.local}"
case "$PREFIX" in /*) ;; *) PREFIX="$ROOT/$PREFIX" ;; esac

FAIL=0
step() { printf '\n== %s\n' "$1"; }

# ---- 1. shell tests --------------------------------------------------------
step "shell tests"
for t in tests/shell/test_*.sh; do
  [ -f "$t" ] || continue
  echo "-- $t"
  bash "$t" || FAIL=1
done

LIB_READY=0
if ls "$PREFIX"/lib/libdocling_pdf* >/dev/null 2>&1 && [ -f "$PREFIX/include/docling_pdf.hpp" ]; then LIB_READY=1; fi
if [ "$LIB_READY" -eq 0 ]; then
  echo
  echo "NOTE: docling-pdf is not installed in $PREFIX (run scripts/build_lib.sh)."
  echo "      Only the library-independent tests run."
fi

# ---- 1b. Python tests of the viewer server (standard library only; .venv when python-env created one) ----
step "Python tests (viewer server)"
if [ -x .venv/bin/python ]; then PY=.venv/bin/python; else PY=python3; fi
if command -v "$PY" >/dev/null 2>&1; then
  PYTHONDONTWRITEBYTECODE=1 "$PY" -m unittest discover -s tests -p "test_*.py" || FAIL=1
else
  echo "python3 not found"; FAIL=1
fi

# ---- 2. C++ tests ----------------------------------------------------------
if [ -f cpp/CMakeLists.txt ]; then
  step "C++ tests"
  BUILD_DIR="$ROOT/cpp/build"
  CMAKE_ARGS=(-S cpp -B "$BUILD_DIR" -DCMAKE_BUILD_TYPE=Release)
  [ "$LIB_READY" -eq 1 ] && CMAKE_ARGS+=("-DCMAKE_PREFIX_PATH=$PREFIX" -DDPDF_WITH_LIBRARY=ON) || CMAKE_ARGS+=(-DDPDF_WITH_LIBRARY=OFF)
  if cmake "${CMAKE_ARGS[@]}" >/dev/null && cmake --build "$BUILD_DIR" --parallel >/dev/null; then
    ctest --test-dir "$BUILD_DIR" --output-on-failure || FAIL=1
  else
    echo "C++ configure/build failed"; FAIL=1
  fi
fi

# ---- 3. Rust tests ---------------------------------------------------------
if [ -f rust/Cargo.toml ] && command -v cargo >/dev/null; then
  step "Rust tests"
  if [ "$LIB_READY" -eq 1 ]; then
    export DOCLING_PDF_LIB_DIR="$PREFIX/lib"
    (cd rust && cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace) || FAIL=1
  else
    (cd rust && cargo test -p dpdf-core) || FAIL=1
  fi
fi

echo
if [ "$FAIL" -eq 0 ]; then echo "OK: all tests passed"; else echo "FAIL: see above"; fi
exit "$FAIL"
