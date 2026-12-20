#!/usr/bin/env bash
# Build docling-pdf from the source zip and install it into a project-local prefix.
#
#   _source/docling-pdf-main.zip --unzip--> _source/docling-pdf-main/
#   cmake configure + build (Release, no Python) in _source/build-native
#   cmake --install --prefix .local
#
# The first configure fetches the bundled third-party libraries at pinned versions,
# so it needs git and network access (see Docs/Quickstart.md for the offline route).
#
# Usage: scripts/build_lib.sh [--dry-run] [--clean-build] [--skip-verify] [-h|--help]
# Exit : 0 ok, 1 build/prerequisite failure, 2 bad usage
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

DRY_RUN=0
CLEAN=0
VERIFY=1

usage() {
  cat <<'EOF'
Usage: scripts/build_lib.sh [options]

Unpacks the docling-pdf source zip, builds the native library with CMake and installs it
into the project-local prefix (default .local). Settings come from .env (see .env.example).

Options:
  --dry-run       print every step and command without running it or writing files
  --clean-build   remove the CMake build folder first (the install prefix is kept)
  --skip-verify   do not compile and run the version() check program after installing
  -h, --help      show this help
EOF
}

while [ $# -gt 0 ]; do
  case "$1" in
    --dry-run) DRY_RUN=1 ;;
    --clean-build) CLEAN=1 ;;
    --skip-verify) VERIFY=0 ;;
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
load_env DOCLING_PDF_PREFIX DOCLING_PDF_ZIP DOCLING_PDF_SRC_DIR DOCLING_PDF_BUILD_DIR BUILD_JOBS
abs() { case "$1" in /*) printf '%s' "$1" ;; *) printf '%s/%s' "$ROOT" "$1" ;; esac; }
PREFIX="$(abs "${DOCLING_PDF_PREFIX:-.local}")"
ZIP="$(abs "${DOCLING_PDF_ZIP:-_source/docling-pdf-main.zip}")"
SRC_PARENT="$(abs "${DOCLING_PDF_SRC_DIR:-_source}")"
BUILD_DIR="$(abs "${DOCLING_PDF_BUILD_DIR:-_source/build-native}")"
SRC_DIR="$SRC_PARENT/docling-pdf-main"
JOBS="${BUILD_JOBS:-$( (sysctl -n hw.ncpu 2>/dev/null || nproc 2>/dev/null || echo 4) | head -1)}"

say() { printf '== %s\n' "$*"; }
# Print the command; run it unless this is a dry run.
run() {
  printf '+ %s\n' "$*"
  if [ "$DRY_RUN" -eq 0 ]; then "$@"; fi
}
fail() { echo "error: $*" >&2; exit 1; }
# In a dry run a problem is only reported; otherwise it stops the script.
problem() { if [ "$DRY_RUN" -eq 1 ]; then echo "warning (dry run): $*"; else fail "$*"; fi; }

say "docling-pdf library build"
echo "root:    $ROOT"
echo "zip:     $ZIP"
echo "source:  $SRC_DIR"
echo "build:   $BUILD_DIR"
echo "prefix:  $PREFIX"

# ---- 1. prerequisites ------------------------------------------------------
say "check prerequisites"
for tool in cmake git unzip; do
  command -v "$tool" >/dev/null 2>&1 || problem "$tool is required but not on PATH"
done
if command -v cmake >/dev/null 2>&1; then
  CMAKE_VERSION="$(cmake --version | head -1 | awk '{print $3}')"
  MAJOR="${CMAKE_VERSION%%.*}"; REST="${CMAKE_VERSION#*.}"; MINOR="${REST%%.*}"
  if [ "$MAJOR" -lt 3 ] || { [ "$MAJOR" -eq 3 ] && [ "$MINOR" -lt 27 ]; }; then
    problem "CMake 3.27 or newer is required (found $CMAKE_VERSION)"
  fi
  echo "cmake $CMAKE_VERSION"
fi
command -v c++ >/dev/null 2>&1 || command -v clang++ >/dev/null 2>&1 || problem "a C++20 compiler (c++, clang++ or g++) is required"
[ -f "$ZIP" ] || problem "source zip not found: $ZIP"

# ---- 2. unpack (only when needed; never delete the zip) --------------------
say "unpack source"
if [ -f "$SRC_DIR/CMakeLists.txt" ]; then
  echo "already unpacked: $SRC_DIR"
else
  run mkdir -p "$SRC_PARENT"
  run unzip -q -o "$ZIP" -d "$SRC_PARENT"
  if [ "$DRY_RUN" -eq 0 ] && [ ! -f "$SRC_DIR/CMakeLists.txt" ]; then
    fail "the zip did not contain docling-pdf-main/CMakeLists.txt"
  fi
fi

# ---- 3. configure, build, install -----------------------------------------
if [ "$CLEAN" -eq 1 ]; then
  say "clean build folder"
  # Safety: only ever remove a folder named like a build folder inside the source parent.
  case "$BUILD_DIR" in
    "$SRC_PARENT"/*build*) run rm -rf "$BUILD_DIR" ;;
    *) fail "refusing to remove $BUILD_DIR (not a build folder inside $SRC_PARENT)" ;;
  esac
fi

say "configure"
run cmake -S "$SRC_DIR" -B "$BUILD_DIR" -DDOCLING_PDF_BUILD_PYTHON=OFF -DCMAKE_BUILD_TYPE=Release
say "build (this takes a while the first time)"
run cmake --build "$BUILD_DIR" --config Release --parallel "$JOBS"
say "install"
run cmake --install "$BUILD_DIR" --config Release --prefix "$PREFIX"

# ---- 4. verify with the version() program from the installation guide -----
if [ "$VERIFY" -eq 1 ]; then
  say "verify"
  if [ "$DRY_RUN" -eq 1 ]; then
    echo "+ compile and run a program that prints docling_pdf::version()"
  else
    TMP="$(mktemp -d)"
    trap 'rm -rf "$TMP"' EXIT
    cat >"$TMP/hello.cpp" <<'EOF'
#include <docling_pdf.hpp>
#include <iostream>
int main() { std::cout << "docling-pdf " << docling_pdf::version() << "\n"; }
EOF
    LIBDIR="$PREFIX/lib"
    [ -d "$LIBDIR" ] || LIBDIR="$(dirname "$(ls "$PREFIX"/lib*/libdocling_pdf* | head -1)")"
    c++ -std=c++20 "$TMP/hello.cpp" -o "$TMP/hello" -I"$PREFIX/include" -L"$LIBDIR" -ldocling_pdf -Wl,-rpath,"$LIBDIR"
    "$TMP/hello"
  fi
fi

# ---- 5. record the locations in .env (created from .env.example when missing) ----
say "update .env"
set_env() { # set_env KEY VALUE : replace the line or append it
  local key="$1" value="$2"
  if grep -q "^${key}=" .env 2>/dev/null; then
    sed -i.bak "s|^${key}=.*|${key}=${value}|" .env && rm -f .env.bak
  else
    printf '%s=%s\n' "$key" "$value" >>.env
  fi
}
if [ "$DRY_RUN" -eq 1 ]; then
  echo "+ would set DOCLING_PDF_PREFIX=$PREFIX and DOCLING_PDF_LIB_DIR in .env"
else
  [ -f .env ] || cp .env.example .env
  LIBDIR="$PREFIX/lib"
  [ -d "$LIBDIR" ] || LIBDIR="$(dirname "$(ls "$PREFIX"/lib*/libdocling_pdf* | head -1)")"
  set_env DOCLING_PDF_PREFIX "$PREFIX"
  set_env DOCLING_PDF_LIB_DIR "$LIBDIR"
  echo "DOCLING_PDF_PREFIX=$PREFIX"
  echo "DOCLING_PDF_LIB_DIR=$LIBDIR"
fi

say "done"
