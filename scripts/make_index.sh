#!/usr/bin/env bash
# Write output/index.html: the landing page of the local viewer (scripts/start.sh).
#
#   scripts/make_index.sh [output_dir]        (default: output)
#
# The page lists every HTML report found in the folder, newest first, with the JSON, CSV, PNG and PDF files of the
# same run, shows the selected report in a viewer pane, and has an upload form (served by scripts/viewer_server.py).
# It is static HTML: inline CSS, no external requests, and a Content-Security-Policy. The one small inline script
# (upload feedback) is allowed by its SHA-256 hash only; without it the form still works. File names are escaped.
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
  NAV="<p class=\"empty\">No report yet. Upload a PDF above, or put PDFs in <code>input/</code> and run <code>scripts/run_demos.sh</code>, then reload this page.</p>"
  VIEW="<iframe name=\"viewer\" title=\"Report viewer\" sandbox=\"allow-top-navigation-by-user-activation\" srcdoc=\"<body style='font:20px system-ui,sans-serif;margin:40px;color:#525252'><h2>Nothing to show yet</h2><p>Upload a PDF on the left. Its report opens here.</p></body>\"></iframe>"
else
  NAV="<ul class=\"runs\">$RUNS</ul>"
  # The newest report is the last one in the sorted glob, i.e. FIRST of the prepended list.
  VIEW="<iframe name=\"viewer\" title=\"Report viewer\" src=\"$FIRST\" sandbox=\"allow-top-navigation-by-user-activation\"></iframe>"
fi

# Upload limit shown to the user (the server enforces it): VIEWER_MAX_UPLOAD_MB, default 50.
MAX_MB="${VIEWER_MAX_UPLOAD_MB:-50}"
case "$MAX_MB" in ''|*[!0-9.]*) MAX_MB=50 ;; esac

# The upload feedback script. Its hash goes into the Content-Security-Policy, so nothing else can run.
SCRIPT="$(cat <<'JS'
(function(){
var f=document.getElementById('upload-form');if(!f)return;
var i=document.getElementById('upload-file'),s=document.getElementById('upload-status'),b=document.getElementById('upload-button');
var mb=f.getAttribute('data-max-mb'),busy=false;
function say(t,bad){s.textContent=t;s.className=bad?'status bad':'status';}
f.addEventListener('submit',function(e){
var x=i.files&&i.files[0];
if(!x){e.preventDefault();say('Choose a PDF file first.',true);return;}
if(!/\.pdf$/i.test(x.name)){e.preventDefault();say('Only .pdf files are accepted.',true);return;}
if(x.size>mb*1048576){e.preventDefault();say('The file is larger than the limit of '+mb+' MB.',true);return;}
busy=true;b.disabled=true;say('Uploading and analysing '+x.name+' ... a large PDF can take a minute.');});
var v=document.querySelector('iframe[name=viewer]');
if(v)v.addEventListener('load',function(){if(!busy)return;busy=false;b.disabled=false;i.value='';
say('Finished. Use "Refresh the run list" in the result to add the run to the list.');});
})();
JS
)"
CSP="default-src 'none'; style-src 'unsafe-inline'; img-src data:; frame-src 'self'; form-action 'self'"
HASH=""
if command -v openssl >/dev/null 2>&1; then
  HASH="$(printf '%s' "$SCRIPT" | openssl dgst -sha256 -binary | openssl base64 -A)"
fi
if [ -n "$HASH" ]; then
  CSP="$CSP; script-src 'sha256-$HASH'"
  SCRIPT_TAG="<script>$SCRIPT</script>"
else
  SCRIPT_TAG=""   # no hash tool: the form still works, only the live feedback is missing
fi

TMP="$DIR/.index.tmp.$$"
trap 'rm -f "$TMP"' EXIT
cat > "$TMP" <<EOF
<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="$CSP">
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
.tab{font-size:15px;margin-left:4px;white-space:nowrap}
details{margin-top:5px}
summary{cursor:pointer;font-size:15px;color:#525252}
details ul{margin:4px 0 0 4px;max-height:200px;overflow:auto;font-size:15px}
details li{padding:1px 0}
.empty{color:#525252}
.upload{background:#f4f4f4;border:1px solid #e0e0e0;padding:10px 12px;margin:0 0 14px}
.upload label{display:block;font-weight:600;margin-bottom:6px}
.upload input[type=file]{display:block;width:100%;font-size:15px;margin-bottom:8px}
.upload button{font:inherit;font-size:17.5px;background:#0f62fe;color:#fff;border:0;padding:8px 16px;cursor:pointer}
.upload button:hover{background:#0043ce}
.upload button:disabled{background:#8d8d8d;cursor:wait}
.status{margin:8px 0 0;font-size:15px;color:#525252}
.status.bad{color:#a2191f;font-weight:600}
.about{margin-top:14px;font-size:15px;color:#525252}
.about h2{margin-top:0}
.about ul{margin:4px 0 0 16px;padding:0}
.stage{flex:1;min-width:0;display:flex}
iframe{flex:1;border:0;background:#fff;width:100%;height:100%}
.placeholder{margin:40px;color:#525252}
code{background:#ececec;padding:0 4px;border-radius:3px}
@media (max-width:760px){main{flex-direction:column}nav{width:100%;max-width:none;max-height:40%;border-right:0;border-bottom:1px solid #e0e0e0}}
</style></head><body>
<header><h1>docling-pdf demo</h1><p>Reports of the C++ and the Rust demo. Static page: no external requests, no framework.</p></header>
<main>
<nav>
<form id="upload-form" class="upload" action="/upload" method="post" enctype="multipart/form-data" target="viewer" data-max-mb="$MAX_MB">
<label for="upload-file">Upload a PDF</label>
<input id="upload-file" name="file" type="file" accept=".pdf,application/pdf" required>
<button id="upload-button" type="submit">Upload and analyse</button>
<p id="upload-status" class="status" role="status" aria-live="polite">PDF only, up to $MAX_MB MB. It is analysed with docling-pdf and the report opens on the right.</p>
</form>
<h2>Runs (newest first)</h2>$NAV
<div class="about"><h2>In a report</h2><ul>
<li>Upload PDFs: they are stored in <code>input/uploads/</code> and processed like any other input.</li>
<li>Toggle the word, line, shape, image and table boxes on every page.</li>
<li>Read the text, the reading order, the shapes, the images and the words in tables.</li>
<li>Tables and reading order are demo post-processing, not docling-pdf output.</li>
</ul></div></nav>
<section class="stage">$VIEW</section>
</main>$SCRIPT_TAG</body></html>
EOF
mv "$TMP" "$DIR/index.html"
trap - EXIT
echo "wrote $DIR/index.html ($COUNT report(s))"
