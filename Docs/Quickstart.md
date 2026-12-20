# Quickstart

This project builds docling-pdf from its source zip and runs two demos on it: one in C++20 and one in Rust.
Both have the same commands and write the same JSON, CSV and PNG files.

## Requirements

| Tool | Used for |
|---|---|
| `cmake` 3.20 or newer, a C++20 compiler, `git`, `unzip` | building docling-pdf and the C++ demo |
| `cargo` (Rust 1.75 or newer) | the Rust demo |
| Network access | only for the first `build_lib.sh` run: CMake fetches the bundled third-party libraries |

The Python demo of docling-pdf and the Python UI are **not** used. Nothing else is installed.

## 1. Configure

```bash
cp .env.example .env      # every variable has a default, so this step is optional
```

`.env` is not committed. `.env.example` lists the variables: the install prefix of the library, the source zip, the
parser threads (`DPDF_THREADS`) and `APP_HOST`, `APP_PORT` and `APP_START_CMD` for `scripts/start.sh`. Port 5000 is
never used (AirDrop on macOS).

## 2. Build docling-pdf (once)

```bash
scripts/build_lib.sh              # unzips _source/docling-pdf-main.zip, builds, installs into .local/
scripts/build_lib.sh --dry-run    # prints every step and writes nothing
```

The first run takes a long time. Without network access, use the offline route in the docling-pdf documentation
(`docs/getting_started/installation.md` inside the zip), then set `DOCLING_PDF_PREFIX` in `.env`.

## 3. Run the demos

Put PDFs in `input/` (any depth: the folder is read recursively), then:

```bash
scripts/run_demos.sh                 # C++ and Rust demo
scripts/run_demos.sh --cpp           # only C++
scripts/run_demos.sh --rust          # only Rust
scripts/run_demos.sh --input some/folder --out some/results
```

When the input folder has no PDF, each demo first writes three fixture PDFs (a text document, a ruled table and an
edited document with a rotated page) and uses those.

Results are written to `output/` as `YYYYmmdd_HHMMSS_<name>.<ext>` in UTC. An existing file is never
overwritten: a second file with the same name gets `_2`, `_3`, and so on.

| File | Content |
|---|---|
| `<ts>_<pdf>.json` | the document: info, pages, words, lines, shapes, images and the demo `structure` |
| `<ts>_<pdf>_words.csv`, `_lines.csv`, `_shapes.csv`, `_images.csv`, `_tables.csv` | the same data as CSV |
| `<ts>_<pdf>_page<N>.png` | one render per page |
| `<ts>_report.html` | the self-contained HTML report of all PDFs of the run |

The exact fields are in [JsonSchema.md](JsonSchema.md).

## 4. Look at the HTML report

Open `output/<ts>_report.html` in a browser. It works from the file, offline: the page images are embedded and
there are no scripts. Check boxes switch the box overlays (words, lines, shapes, images, detected tables) on each page.

### The local viewer

```bash
scripts/start.sh      # prints "URL: http://127.0.0.1:8765" and runs in the background
scripts/stop.sh       # stops it
```

Open the URL. `/` shows `output/index.html`, a landing page with two parts:

| Part | What you can do |
|---|---|
| Run list (left) | See every report of `output/`, newest first, labelled "C++ demo" or "Rust demo". Click one to open it in the viewer. "new tab" opens it alone. "N files of this run" lists the JSON, CSV, PNG and PDF files of that run; a click opens the file. |
| Viewer (right) | Shows the selected report. The newest report opens first. In a report you switch the word, line, shape, image and table boxes on every page, and read the text, reading order, shapes, images, words and detected tables. |

The page is static: no scripts and no external requests (a Content-Security-Policy enforces this), and file names
are escaped. It is written by `scripts/make_index.sh`, which `run_demos.sh` and `start.sh` call, so it is always
current. Run `scripts/make_index.sh [folder]` yourself after a manual `dpdf-demo demo`. With no report yet, the page
says so and shows how to create one. `index.html` is a navigation page, so each call rewrites it. Reports and data
files are never overwritten.

`start.sh` runs `python3 -m http.server` bound to `APP_HOST`, unless `APP_START_CMD` is set (quote the whole value in
`.env`). It needs `python3` only for this optional step.

## 5. Use the commands directly

The binaries are `cpp/build/dpdf-demo` and `rust/target/debug/dpdf-demo` (or `cargo run -p dpdf-demo --`
from `rust/`, with `DOCLING_PDF_LIB_DIR` pointing to `.local/lib`).

```bash
dpdf-demo version
dpdf-demo generate --out fixtures            # the three fixture PDFs
dpdf-demo info input/report.pdf              # document info as JSON
dpdf-demo text input/report.pdf              # plain text
dpdf-demo cells input/report.pdf --kind lines --format json
dpdf-demo shapes input/report.pdf            # CSV
dpdf-demo images input/report.pdf            # CSV
dpdf-demo render input/report.pdf --scale 2  # PNG per page
dpdf-demo edit input/report.pdf              # rotate page 1, stamp text, write and verify
dpdf-demo structure input/report.pdf         # reading order and ruled tables (demo post-processing)
dpdf-demo report input/report.pdf --html     # JSON and HTML report
dpdf-demo batch                              # one JSON per PDF and batch_summary.csv
dpdf-demo demo                               # everything above for every PDF
```

Options: `--input`, `--out`, `--scale`, `--threads`, `--timestamp`, `--html`, `--kind`, `--format`, `--to`.
Exit codes: 0 ok, 1 error, 2 usage error, 3 password error.

`structure` and the `structure` part of the JSON are **not** docling-pdf output: they are rule-based demo
post-processing with clear limits, described in [PostProcessing.md](PostProcessing.md).

## 6. Test

```bash
bash tests/run_tests.sh      # shell tests, C++ (ctest), Rust (fmt, clippy -D warnings, tests, parity)
```

It exits 0 when everything passes. The C++ and Rust demos are compared by `rust/dpdf-demo/tests/parity.rs`, which
needs the C++ binary (`cpp/build/dpdf-demo`) and skips with a message when it is missing.

## 7. Clean up

```bash
scripts/cleanup.sh --dry-run   # list what would be removed
scripts/cleanup.sh             # stops the server, removes .run, rust/target, cpp/build and _source/build-native
```

The installed library (`.local/`) and your `input/` and `output/` files are kept.
