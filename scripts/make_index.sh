#!/usr/bin/env bash
# Write output/index.html: the landing page of the local viewer (scripts/start.sh).
#
#   scripts/make_index.sh [output_dir]        (default: output)
#
# The page lists every HTML report found in the folder, newest first, with the JSON, CSV, PNG and PDF files of the
# same run, and shows the selected report in a viewer pane. It is static: inline CSS only, no scripts and no
# external requests (a Content-Security-Policy says so). File names are escaped.
# index.html is a navigation page that is rebuilt on every call, so it is the one file that is overwritten.
# Exit : 0 ok, 1 folder cannot be written, 2 bad usage
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

case "${1:-}" in
  -h | --help)
    sed -n '2,10p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
    exit 0
    ;;
  -*) echo "error: unknown option: $1" >&2; exit 2 ;;
esac
[ $# -le 1 ] || { echo "error: too many arguments" >&2; exit 2; }

DIR="${1:-$ROOT/output}"
case "$DIR" in /*) ;; *) DIR="$PWD/$DIR" ;; esac
mkdir -p "$DIR" || { echo "error: cannot create $DIR" >&2; exit 1; }
[ -w "$DIR" ] || { echo "error: $DIR is not writable" >&2; exit 1; }

# Escape for HTML text and attributes; encode for a relative URL.
esc() { sed -e 's/&/\&amp;/g' -e 's/</\&lt;/g' -e 's/>/\&gt;/g' -e 's/"/\&quot;/g' -e "s/'/\&#39;/g"; }
url() {
  sed -e 's/%/%25/g' -e 's/ /%20/g' -e 's/#/%23/g' -e 's/?/%3F/g' -e 's/"/%22/g' -e "s/'/%27/g" \
      -e 's/</%3C/g' -e 's/>/%3E/g' -e 's/&/%26/g'
}

RUNS=""     # list items, newest first (each report is prepended; the glob is sorted oldest first)
FIRST=""    # the newest report
COUNT=0
for f in "$DIR"/*.html; do
  [ -f "$f" ] || continue
  name="$(basename "$f")"
  [ "$name" = "index.html" ] && continue
  COUNT=$((COUNT + 1))
  ts="${name:0:15}"
  who="report"
  if grep -q 'Rust demo, generated' "$f" 2>/dev/null; then who="Rust demo"; fi
  if grep -q 'C++ demo, generated' "$f" 2>/dev/null; then who="C++ demo"; fi

  files=""
  n=0
  case "$ts" in
    [0-9][0-9][0-9][0-9][0-9][0-9][0-9][0-9]_[0-9][0-9][0-9][0-9][0-9][0-9])
      for g in "$DIR/${ts}"_*; do
        [ -f "$g" ] || continue
        gn="$(basename "$g")"
        case "$gn" in *.html) continue ;; esac
        n=$((n + 1))
        files="$files<li><a href=\"$(printf '%s' "$gn" | url)\" target=\"viewer\">$(printf '%s' "$gn" | esc)</a></li>"
      done
      ;;
  esac

  href="$(printf '%s' "$name" | url)"
  label="$(printf '%s' "$name" | esc)"
  item="<li class=\"run\"><a class=\"report\" href=\"$href\" target=\"viewer\">$label</a> <span class=\"who\">$who</span>"
  item="$item <a class=\"tab\" href=\"$href\" target=\"_blank\" rel=\"noopener\">new tab</a>"
  if [ "$n" -gt 0 ]; then
    item="$item<details><summary>$n files of this run</summary><ul>$files</ul></details>"
  fi
  item="$item</li>"
  RUNS="$item$RUNS"
  FIRST="$href"
done

if [ "$COUNT" -eq 0 ]; then
  NAV="<p class=\"empty\">No report yet. Put PDFs in <code>input/</code> and run <code>scripts/run_demos.sh</code>, then reload this page. Without PDFs the demos use their own fixture files.</p>"
  VIEW="<div class=\"placeholder\"><h2>Nothing to show yet</h2><p>Run <code>scripts/run_demos.sh</code>. The report of the newest run opens here.</p></div>"
else
  NAV="<ul class=\"runs\">$RUNS</ul>"
  # The newest report is the last one in the sorted glob, i.e. FIRST of the prepended list.
  VIEW="<iframe name=\"viewer\" title=\"Report viewer\" src=\"$FIRST\" sandbox></iframe>"
fi

TMP="$DIR/.index.tmp.$$"
trap 'rm -f "$TMP"' EXIT
cat > "$TMP" <<EOF
<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; img-src data:; frame-src 'self'">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>docling-pdf demo</title>
<style>
*{box-sizing:border-box}
body{margin:0;font:17.5px/1.45 system-ui,-apple-system,"Segoe UI",sans-serif;color:#161616;background:#f4f4f4;display:flex;flex-direction:column;height:100vh}
header{background:#161616;color:#fff;padding:10px 16px}
header h1{margin:0;font-size:21px;font-weight:600}
header p{margin:2px 0 0;font-size:15px;color:#c6c6c6}
main{flex:1;display:flex;min-height:0}
nav{width:420px;max-width:45%;overflow:auto;background:#fff;border-right:1px solid #e0e0e0;padding:12px 14px}
nav h2{margin:0 0 6px;font-size:16px;text-transform:uppercase;letter-spacing:.04em;color:#525252}
.runs,.runs ul{list-style:none;margin:0;padding:0}
.run{padding:8px 0;border-bottom:1px solid #e8e8e8}
.run a{color:#0f62fe;text-decoration:none;word-break:break-all}
.run a:hover{text-decoration:underline}
.who{font-size:14px;background:#e0e0e0;border-radius:8px;padding:1px 7px;color:#393939}
.tab{font-size:15px;margin-left:4px}
details{margin-top:5px}
summary{cursor:pointer;font-size:15px;color:#525252}
details ul{margin:4px 0 0 4px;max-height:200px;overflow:auto;font-size:15px}
details li{padding:1px 0}
.empty{color:#525252}
.about{margin-top:14px;font-size:15px;color:#525252}
.about h2{margin-top:0}
.about ul{margin:4px 0 0 16px;padding:0}
.stage{flex:1;min-width:0;display:flex}
iframe{flex:1;border:0;background:#fff;width:100%;height:100%}
.placeholder{margin:40px;color:#525252}
code{background:#ececec;padding:0 4px;border-radius:3px}
@media (max-width:760px){main{flex-direction:column}nav{width:100%;max-width:none;max-height:40%;border-right:0;border-bottom:1px solid #e0e0e0}}
</style></head><body>
<header><h1>docling-pdf demo</h1><p>Reports of the C++ and the Rust demo. Everything on this page is static: no scripts, no external requests.</p></header>
<main>
<nav><h2>Runs (newest first)</h2>$NAV
<div class="about"><h2>In a report</h2><ul>
<li>Toggle the word, line, shape, image and table boxes on every page.</li>
<li>Read the text, the reading order, the shapes, the images and the words in tables.</li>
<li>Tables and reading order are demo post-processing, not docling-pdf output.</li>
</ul></div></nav>
<section class="stage">$VIEW</section>
</main></body></html>
EOF
mv "$TMP" "$DIR/index.html"
trap - EXIT
echo "wrote $DIR/index.html ($COUNT report(s))"
