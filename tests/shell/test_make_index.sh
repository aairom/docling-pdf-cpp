#!/usr/bin/env bash
# Tests of scripts/make_index.sh, the landing page of the local viewer. No library and no network needed;
# every test works in a scratch folder and never touches the real output/ folder.
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SCRIPT="$ROOT/scripts/make_index.sh"
FAILED=0
pass() { echo "  ok   - $1"; }
bad() { echo "  FAIL - $1"; FAILED=1; }
check() { # check DESCRIPTION EXIT-CODE
  if [ "$2" -eq 0 ]; then pass "$1"; else bad "$1"; fi
}
has() { grep -qF -- "$2" "$1"; }      # has FILE TEXT
lacks() { ! grep -qF -- "$2" "$1"; }  # lacks FILE TEXT

[ -x "$SCRIPT" ]; check "make_index.sh is executable" $?
bash -n "$SCRIPT"; check "make_index.sh has valid syntax" $?

mkdir -p "$ROOT/_source"
SCRATCH="$(mktemp -d 2>/dev/null || mktemp -d "$ROOT/_source/test-tmp.XXXXXX")"
[ -d "$SCRATCH" ] || { echo "  FAIL - cannot create a scratch folder"; exit 1; }
trap 'rm -rf "$SCRATCH"' EXIT

# usage
OUT="$("$SCRIPT" --help 2>&1)"; RC=$?
check "--help exits 0" "$RC"
OUT="$("$SCRIPT" --bogus 2>&1)"; RC=$?
[ "$RC" -eq 2 ]; check "unknown option exits 2" $?
echo "$OUT" | grep -q -- '--bogus'; check "unknown option is named" $?
"$SCRIPT" a b >/dev/null 2>&1; RC=$?
[ "$RC" -eq 2 ]; check "two folders exit 2" $?

# empty folder: a page with a hint, and a placeholder pane that is the target of the upload form
E="$SCRATCH/empty"
"$SCRIPT" "$E" >/dev/null 2>&1; RC=$?
check "empty folder exits 0 and creates the folder" "$RC"
[ -f "$E/index.html" ]; check "empty folder gets an index.html" $?
has "$E/index.html" "No report yet"; check "empty page explains how to create a report" $?
has "$E/index.html" '<iframe name="viewer"'; check "empty page has a viewer pane for the upload result" $?
has "$E/index.html" 'srcdoc='; check "the empty viewer pane is a placeholder, not a report" $?
lacks "$E/index.html" ' src="'; check "the empty viewer pane loads nothing" $?
has "$E/index.html" 'action="/upload"'; check "empty page has the upload form" $?

# two runs: newest first, the newest one is shown, files of the run are listed
R="$SCRATCH/runs"
mkdir -p "$R"
echo '<html><body>Rust demo, generated 20260101_000000</body></html>' > "$R/20260101_000000_report.html"
echo '<html><body>C++ demo, generated 20260102_000000</body></html>' > "$R/20260102_000000_report.html"
echo '{}' > "$R/20260102_000000_doc.json"
echo 'a,b' > "$R/20260102_000000_doc_words.csv"
echo 'x' > "$R/20260101_000000_other.json"
"$SCRIPT" "$R" >/dev/null 2>&1; RC=$?
check "folder with reports exits 0" "$RC"
I="$R/index.html"
has "$I" '<iframe name="viewer"'; check "page has a viewer pane" $?
has "$I" 'src="20260102_000000_report.html"'; check "viewer opens the newest report" $?
FIRST_POS="$(grep -bo '20260102_000000_report.html' "$I" | head -1 | cut -d: -f1)"
SECOND_POS="$(grep -bo '20260101_000000_report.html' "$I" | head -1 | cut -d: -f1)"
[ "$FIRST_POS" -lt "$SECOND_POS" ]; check "the newest run is listed first" $?
has "$I" 'C++ demo'; check "the C++ run is labelled" $?
has "$I" 'Rust demo'; check "the Rust run is labelled" $?
has "$I" '2 files of this run'; check "the files of a run are counted" $?
has "$I" '20260102_000000_doc.json'; check "the files of a run are linked" $?
lacks "$I" 'href="index.html"'; check "index.html does not list itself" $?

# the page is static and says so
has "$I" "default-src 'none'"; check "a Content-Security-Policy blocks everything but inline style and data images" $?
has "$I" 'sandbox'; check "the viewer pane is sandboxed" $?
has "$I" "form-action 'self'"; check "the form can only post to this server" $?
has "$I" 'method="post" enctype="multipart/form-data" target="viewer"'; check "the upload form posts multipart to the viewer pane" $?
has "$I" 'accept=".pdf,application/pdf"'; check "the file chooser offers PDFs only" $?
has "$I" 'required'; check "the file is required" $?
lacks "$I" 'onclick='; check "no inline event handlers" $?
lacks "$I" 'src="http'; check "nothing is loaded from another site" $?
# the single inline script is allowed by its own hash only (when openssl exists); the form works without it
if command -v openssl >/dev/null 2>&1; then
  has "$I" "script-src 'sha256-"; check "the inline script is allowed by hash" $?
  NSCRIPT="$(grep -o '<script' "$I" | wc -l | tr -d ' ')"
  [ "$NSCRIPT" -eq 1 ]; check "the page has exactly one script" $?
  # the hash in the policy must be the SHA-256 of the exact script text
  WANT="$(sed -n "s/.*script-src 'sha256-\([^']*\)'.*/\1/p" "$I" | head -1)"
  GOT="$(python3 -c 'import sys,re,hashlib,base64
t=open(sys.argv[1],encoding="utf-8").read()
m=re.search(r"<script>(.*?)</script>",t,re.S)
print(base64.b64encode(hashlib.sha256(m.group(1).encode()).digest()).decode() if m else "")' "$I")"
  [ -n "$WANT" ] && [ "$WANT" = "$GOT" ]; check "the policy hash matches the inline script" $?
else
  lacks "$I" "<script"; check "without openssl the page has no script" $?
fi

# a second call rebuilds the page and keeps the reports
"$SCRIPT" "$R" >/dev/null 2>&1; RC=$?
check "a second call exits 0" "$RC"
[ -f "$R/20260101_000000_report.html" ] && [ -f "$R/20260102_000000_report.html" ]; check "the reports are kept" $?
[ -z "$(ls -A "$R" | grep '^\.index\.tmp')" ]; check "no temporary file is left behind" $?

# hostile file names are escaped in text and encoded in links
H="$SCRATCH/hostile"
mkdir -p "$H"
echo '<html></html>' > "$H/20260103_000000_report.html"
echo 'x' > "$H/20260103_000000_a<b>&\"c d#e.png"
"$SCRIPT" "$H" >/dev/null 2>&1; RC=$?
check "hostile file names do not break the script" "$RC"
lacks "$H/index.html" '<b>'; check "a < in a file name is escaped" $?
has "$H/index.html" '&lt;b&gt;&amp;&quot;c d#e.png'; check "the file name is shown escaped" $?
has "$H/index.html" '%3Cb%3E%26%22c%20d%23e.png'; check "the link is URL-encoded" $?

# an unwritable target fails with exit 1 (skipped for root, who can write anywhere)
if [ "$(id -u)" -ne 0 ]; then
  mkdir -p "$SCRATCH/ro"; chmod 555 "$SCRATCH/ro"
  "$SCRIPT" "$SCRATCH/ro" >/dev/null 2>&1; RC=$?
  chmod 755 "$SCRATCH/ro"
  [ "$RC" -eq 1 ]; check "an unwritable folder exits 1" $?
fi

[ "$FAILED" -eq 0 ]
