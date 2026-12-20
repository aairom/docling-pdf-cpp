# docling-pdf demo project: plan

**Plan status: APPROVED by the user (decisions D3 and D4 changed, CSV export added). Implementation runs in Agent mode, one sub-task at a time.**

## Top-level overview

**Goal.** A runnable demonstration of docling-pdf (successor of docling-parse) in **C++** and **Rust**. Both
implementations extract the same things from PDFs and emit the same JSON and CSV. Each CLI also writes a
self-contained static **HTML report** as part of its `demo` run, so no server or UI framework is needed.

**What docling-pdf really provides** (verified in `_source/docling-pdf-main.zip`: `README.md`, `docs/usage/cpp.md`,
`docs/usage/rust.md`, `include/docling_pdf.hpp`):
- Per-page tables: `char_cells`, `word_cells`, `line_cells`, `shapes`, `images`, `widgets`, `hyperlinks`,
  `annotations`, `timings`. Each cell has four corners, font, clip and visibility.
- Plain and layout text, page geometry, and document info, outline and metadata.
- Page rendering (`render`, `crop`, `RenderConfig`) as RGBA pixels.
- `PdfEditor`: new pages (`insert_blank_page`), `draw_text`, metadata, outline, links, rotate, append, encrypt, write.
- Error categories (`PasswordError`, `IoError`, ...), threads, cancellation and logging.
- C++20 header-only SDK (`docling_pdf.hpp`). Rust crates `docling-pdf` and `docling-pdf-sys`, which need
  `DOCLING_PDF_LIB_DIR`.

**What it does NOT provide.** It has no layout analysis, no table detection and no OCR. The project stays within the
primitives (cells, shape lines, images, renders) and adds a clearly labelled **demo post-processing** module
(decision D3, approved) for reading order and ruled tables.

### Architecture decisions

| # | Topic | Decision |
|---|---|---|
| D1 | Library build | `scripts/build_lib.sh` unpacks `_source/docling-pdf-main.zip` into `_source/docling-pdf-main/`. It then configures and builds with CMake (`-DDOCLING_PDF_BUILD_PYTHON=OFF`, Release) and installs into `.local/`. The first configure fetches the bundled libraries at pinned versions, so it needs network access and git. The script is idempotent and never deletes the zip. `.env` carries `DOCLING_PDF_PREFIX` and `DOCLING_PDF_LIB_DIR`. |
| D2 | Demo PDFs | The zip contains no PDFs. `PdfEditor` can add pages, text, metadata, outline and links, but it has no line or rectangle drawing call. So fixtures combine two things: a tiny dependency-free **raw PDF writer** (built-in Helvetica, `re`/`l` strokes) for the ruled-table fixture, and **PdfEditor** for multi-page text, metadata, outline, link and rotation fixtures. Both languages generate the same fixtures. User PDFs go in `input/`, read recursively. `_input/` is also accepted and is git-ignored by the `_*` rule. |
| D3 | Layout and table detection | **APPROVED (demo post-processing).** A post-processing module in C++ and Rust: reading-order grouping of line cells into blocks, and a ruled-table grid built from `shapes` (horizontal and vertical ruling lines) with word cells assigned to grid cells. Output is structured JSON (and one CSV per table), labelled `"source": "demo-postprocessing"`. It handles ruled tables only. Unruled tables and merged cells are documented as out of scope. |
| D4 | Presentation | **CHANGED: no Streamlit and no Python.** Each CLI writes a self-contained static HTML report (inline CSS, base64 PNG render, inline SVG overlay of word, line, shape and image boxes, tables for cells, shapes, images, detected tables, timings and per-page errors). All text is HTML-escaped and the report has no external requests, so it works offline. The report is written by the `demo` command and by `report --html`. |
| D5 | Tests | C++ uses a small header-only assert harness with CTest, so there is no extra download. Rust uses `cargo test` with no external crates, and holds the C++/Rust parity test (it runs both binaries and skips with a message if the C++ binary is missing). `tests/run_tests.sh` is the single entry point the `test-gate` skill detects first. No Python code means no `.venv`. |
| D6 | PNG output | A minimal dependency-free PNG encoder (stored deflate blocks, CRC32, Adler32) in each language, tested by round-trip. The HTML report embeds the PNG as base64 (small encoder in each language). The library's own `app/cli/png.h` in the zip is a reference. |
| D7 | License | MIT, matching docling-pdf. It is documented in `README.md` and `LICENSE`. |
| D8 | Viewing | The report is a file, so opening `output/<timestamp>_report.html` is enough. `scripts/start.sh` optionally serves `output/` on a local port (never 5000) with `scripts/viewer_server.py` (Python standard library; serves `output/` and accepts validated PDF uploads into `input/uploads/`, which run through the same `dpdf-demo demo` command). `stop.sh` and `cleanup.sh` complete the lifecycle scripts. |

### Target layout (per `project-structure.md`)

```
cpp/        CMakeLists.txt, include/, src/ (demo library + CLI), tests/
rust/       Cargo workspace: dpdf-demo (lib + bin), build.rs, tests
scripts/    build_lib.sh, run_demos.sh, start.sh, stop.sh, cleanup.sh
tests/      run_tests.sh (orchestrates ctest, cargo test, shell checks)
Docs/       Quickstart.md, Architecture.md, PostProcessing.md, JsonSchema.md
input/ output/   (.gitkeep tracked, contents ignored)
README.md  LICENSE  .gitignore  .env.example
```

### Shared CLI contract (identical in C++ and Rust)

`dpdf-demo <command> [pdf] [options]` with the commands `version`, `generate`, `info`, `text`, `cells`, `shapes`,
`images`, `render`, `edit`, `structure`, `report`, `batch` and `demo`.
- Output goes to `output/YYYYmmdd_HHMMSS_<name>.<ext>` (`io-folders` skill). JSON can also go to stdout.
- **JSON:** `report` writes one document per PDF: info, per-page geometry, text, counts, cells (with boxes), shapes,
  images, timings, `structure` (blocks and tables) and per-page errors. Schema in `Docs/JsonSchema.md`.
- **CSV:** `cells`, `shapes`, `images` and the detected tables export as CSV (RFC 4180 quoting, header row,
  `page_number` first).
- **HTML:** `report --html` and `demo` write the static report.
- `demo` is the one-command showcase: it uses `input/` PDFs, or generates the fixtures when `input/` is empty, and
  writes JSON, CSV, PNG and HTML for every PDF.
- Errors are mapped to the library's categories and exit codes. Missing and password-protected files get a clear
  message.
- No hard-coded paths, URLs or secrets. Everything comes from `.env` (`secure-config` skill).

---

## Sub-tasks

Each sub-task is independent and reviewable. After each one, update its Status and wait for the user's OK.

### 1. Project scaffold and policy
- **Intent:** Establish the rule-compliant skeleton before any code.
- **Expected outcomes:** Folders exist, `.gitignore` is correct, the license and env template are in place, and
  `tests/run_tests.sh` exists as the gate entry point.
- **Todo:**
  1. Run the `git-hygiene` skill to create `.gitignore`, `input/.gitkeep` and `output/.gitkeep`.
  2. Append `.local/`, `_input/`, `_source/`, `target/`, `build/` and `cpp/build*/`. `_source/` and `_input/` are
     already covered by the `_*/` rule, so list them explicitly as well.
  3. Create `.env.example` (`DOCLING_PDF_PREFIX`, `DOCLING_PDF_LIB_DIR`, report host and port, never 5000) and the
     `LICENSE` file (MIT).
  4. Create the folder skeleton and a first `tests/run_tests.sh`.
  5. Run `git-hygiene --check` and the `secure-config` scan.
- **Relevant context:** `~/.bob/rules/git.md`, `security.md`, `project-structure.md`; skills `git-hygiene`,
  `secure-config`.
- **Status:** `[x] done`

### 2. Library build script (`scripts/build_lib.sh`)
- **Intent:** Build and install docling-pdf from the zip so the C++ and Rust demos can link it.
- **Expected outcomes:** One command produces `.local/include`, `.local/lib` (dylib or so) and
  `.local/share/docling-pdf/pdf_resources`. Re-running is a no-op or an incremental build.
- **Todo:**
  1. Unpack the zip into `_source/` only if it is not already unpacked. Never delete the zip or unrelated files.
  2. Check prerequisites (CMake 3.27 or newer, a C++20 compiler, git, network, zlib) and fail with a clear message.
  3. Configure with `-DDOCLING_PDF_BUILD_PYTHON=OFF -DCMAKE_BUILD_TYPE=Release`, build in parallel, and install into
     `.local/` (`cmake --install --prefix`).
  4. Write or update `DOCLING_PDF_*` entries in `.env`, and verify with the small `version()` program from
     `docs/getting_started/installation.md`.
  5. Support `--clean-build` and `--dry-run`, and document the network requirement and the source-release tarball
     path for offline builds.
  6. Add a shell test (argument handling and dry-run mode) wired into `tests/run_tests.sh`.
- **Relevant context:** zip `CMakeLists.txt`, `cmake/vendor.cmake`, `docs/getting_started/installation.md`,
  `docs/development/building.md`.
- **Status:** `[x] done`

### 3. Fixture PDF generation
- **Intent:** Provide demo PDFs when `input/` is empty, with known content so tests can assert on it.
- **Expected outcomes:** `dpdf-demo generate` writes at least three PDFs to `output/`: a multi-page text document,
  a ruled-table page (shape lines plus aligned text), and an edited document (metadata, outline, link, rotation).
- **Todo:**
  1. Raw PDF writer (objects, xref, content stream with text and stroked lines), unit tested for structure and
     byte offsets.
  2. PdfEditor-based fixtures in C++ (`insert_blank_page`, `draw_text`, `add_metadata`, `add_outline_item`,
     `add_link`, `rotate_page`, `write_to_path`).
  3. The same fixtures in Rust.
  4. Check whether `add_images` and `Picture` can embed a tiny generated image. Include it only if it works without
     external files.
  5. Input discovery helper: recursive scan of `input/` (and `_input/`), ignoring `.gitkeep` and `.DS_Store`.
- **Relevant context:** `docling_pdf.hpp` (`PdfEditor`, `Picture`), the `io-folders` skill, `docs/editing.md`.
- **Status:** `[x] done (C++ side; the Rust side comes with sub-task 6)`

### 4. C++ demo library and CLI: extraction, JSON and CSV
- **Intent:** The core C++ demonstration: parse, extract, render and export, with RAII and exception handling.
- **Expected outcomes:** `info`, `text`, `cells`, `shapes`, `images`, `render` and `report` work on fixtures and on
  user PDFs, with JSON and CSV output. Memory use is bounded by the `Parser` thread and pending-result options.
- **Todo:**
  1. CMake build (C++20, Release flags, warnings as errors, `find_package(DoclingPdf)` against `.local`, rpath).
  2. Minimal JSON writer (escaping, doubles), CSV writer (RFC 4180) and the argument parser (no external
     dependencies).
  3. Extractors that map the `CellTable`, `ShapeTable`, `ImageTable`, `DocumentInfo` and `TimingTable` columns to
     the report structs. Handle per-page failures through `PageResult::error()`.
  4. PNG encoder and `render` and `crop` output.
  5. Error handling by category, with exit codes. Use `set_log_level`.
  6. Unit tests (harness, JSON, CSV, args, PNG, extractors on generated fixtures, password and missing-file paths).
- **Relevant context:** `docs/usage/cpp.md`, `docs/concepts/*`, `docs/api/spec.md` section 8.
- **Status:** `[x] done (46 core and 16 library tests pass)`

### 5. C++ editing, batch, structure and HTML report
- **Intent:** Show `PdfEditor`, multi-document runs, the approved post-processing and the static HTML report.
- **Expected outcomes:** `edit` applies rotate, metadata, text and append, then re-parses the result to prove the
  change. `batch` processes every PDF in `input/`. `structure` runs the D3 module. `demo` writes JSON, CSV, PNG and
  HTML for each PDF.
- **Todo:**
  1. `edit` command with round-trip verification, and `batch` with `Parser({.threads})`.
  2. Post-processing module over plain structs (no library types): reading order and ruled-grid tables (see
     sub-task 9 for the algorithm), unit tested without a PDF.
  3. HTML report generator: escaping, base64, SVG overlay, sections and tables. Unit tested for escaping, structure
     and the absence of external URLs.
  4. `demo` command wiring everything into the output folder, with a timestamped name per file.
  5. Tests for each part, including an integration test on the generated fixtures.
- **Relevant context:** `docs/usage/cpp.md` (edit and errors sections), `tests/cpp/test_threaded_cancellation.cpp`
  in the zip.
- **Status:** `[x] done (C++ side; HTML review gate is sub-task 8)`

### 6. Rust demo crate
- **Intent:** The idiomatic Rust counterpart with the same CLI, JSON, CSV and HTML contract.
- **Expected outcomes:** `cargo run` and `cargo test` pass. The crate depends on the safe `docling-pdf` crate by
  path (`_source/docling-pdf-main/rust/docling-pdf`).
- **Todo:**
  1. Workspace, with a `build.rs` that reads `DOCLING_PDF_LIB_DIR` and adds the rpath (the documented workaround).
  2. A dependency-free error enum implementing `std::error::Error`, with `From<docling_pdf::Error>`, and `?`
     throughout. Borrowing columns, iterators and `Result`-returning APIs, with no `unsafe` in our code.
  3. Ports of the generators, extractors, JSON and CSV writers, PNG and base64 encoders, post-processing module,
     HTML report, and the edit, batch, structure and demo commands.
  4. Unit tests and integration tests, including a thread-sharing test.
  5. `cargo fmt --check` and `cargo clippy -D warnings` as part of the gate.
- **Relevant context:** `docs/usage/rust.md`, `rust/docling-pdf/src/*.rs` and `tests/threads.rs` in the zip.
- **Status:** `[x] done (51 core + 6 unit + 16 integration tests, fmt and clippy -D warnings clean; JSON, CSV and PNG match the C++ output byte for byte)`

### 7. Cross-language parity and JSON schema
- **Intent:** Prove both implementations agree and give consumers a stable contract.
- **Expected outcomes:** `Docs/JsonSchema.md` plus a parity test (in the Rust crate) that runs both CLIs on the
  generated fixtures and compares the JSON and CSV, with a small tolerance for doubles.
- **Todo:** Define the schema and a schema-version field; write the parity test; skip with a clear message if one
  build is missing.
- **Status:** `[x] done (Docs/JsonSchema.md; parity test compares JSON, CSV, PNG and the raw PDF writer; skips if the C++ build is missing; full gate tests/run_tests.sh exits 0)`

### 8. Static HTML report (replaces the Streamlit UI)
- **Intent:** Present the extracted content and processing results with no server and no extra dependencies.
- **Expected outcomes:** The report written by each binary shows, per PDF: document info, each page render with
  word, line, shape, image and table boxes overlaid (toggleable with CSS-only controls), plain text, tables of
  cells, shapes and images, detected tables, timings and per-page errors. It opens offline from `output/`.
- **Todo:**
  1. Implemented as part of sub-tasks 5 and 6 (the generators live in the CLIs). This sub-task is the review gate:
     open the generated report from both binaries and check it visually and by test.
  2. Escape all PDF-derived text. Add a test with hostile strings (`<script>`, quotes, ampersands).
  3. Document the report in `Docs/Quickstart.md`.
  4. Add `scripts/start.sh` and `stop.sh` to serve `output/` locally (optional viewing, D8).
- **Relevant context:** `ui.md` (runs locally, no cloud), `macos.md` (port), skill `project-lifecycle-scripts`.
- **Status:** `[x] done (reviewed in Chrome from both binaries; 3 layout fixes; escaping tests already exist in C++ and Rust; Quickstart text and start.sh/stop.sh move to sub-task 10 where those files are created)`

### 9. Post-processing: ruled-grid sketch and documentation (layout and tables)
- **Intent:** Honestly document the limitation, and demonstrate a workaround built only on the library's primitives.
- **Expected outcomes:** `dpdf-demo structure` in C++ and Rust outputs reading-ordered text blocks and detected ruled
  tables (rows x columns, cell text, bounding boxes) for the ruled-table fixture. `Docs/PostProcessing.md` explains
  the scope, the algorithm and its limits. The output is part of the report JSON, the CSV export, the HTML report
  and the parity test.
- **Todo:**
  1. Reading order: group line cells into blocks by vertical proximity and column gaps, then order the blocks top to
     bottom, left to right.
  2. Ruled table: take the horizontal and vertical lines from `shapes`, merge collinear and near-duplicate lines
     within a tolerance, and find the intersections to build the grid. Reject grids with fewer than 2x2 cells.
     Assign each word cell to a grid cell by its centre point, and join the words in reading order.
  3. The same algorithm in C++ and Rust, over plain structs, unit tested without a PDF. Add one integration test on
     the generated ruled-table fixture.
  4. Document the limits: no unruled tables, no merged or spanning cells, no rotated pages, and no tables that
     continue over pages. Say when to use a model-based tool such as Docling itself.
  5. Label the output `"source": "demo-postprocessing"` so it is never mistaken for a docling-pdf result.
- **Relevant context:** `docs/concepts/documents-and-pages.md` (cells, shape lines), spec section 8 (shape fields and
  `ShapeLineOptions`), and sub-task 3 (the ruled-table fixture).
- **Status:** `[x] done (Docs/PostProcessing.md with algorithm, limits and real-PDF false positives; C++ and Rust structure output byte-identical on input/*.pdf; full gate tests/run_tests.sh exits 0)`

### 10. Lifecycle scripts, documentation and final gates
- **Intent:** Finish to the global standard and verify.
- **Expected outcomes:** `scripts/start.sh`, `stop.sh` and `cleanup.sh` (executable), `scripts/run_demos.sh`,
  `README.md` with Mermaid architecture and workflow diagrams and a License section, `Docs/Quickstart.md` and
  `Docs/Architecture.md` (Mermaid flow), and all gates pass.
- **Todo:**
  1. Run `project-lifecycle-scripts` (no container images are used, so no `cleanup-images.sh`). `cleanup.sh` also
     removes `target/` and the build folders.
  2. Run `project-docs` for README, Quickstart and Architecture, and update the docs when behaviour changes.
  3. Run `test-gate` (exit 0 is required) and `project-audit`.
  4. Do a full clean run: build library, generate fixtures, C++ and Rust demos, parity, HTML report check.
- **Status:** `[x] done (start/stop/cleanup via project-lifecycle-scripts, run_demos.sh, tests/shell/test_lifecycle.sh; README, Quickstart, Architecture checked against real output; timestamps made UTC in C++ to match Rust; secrets scan, gitignore check and project audit pass on the project's own files; full gate tests/run_tests.sh exits 0)`

---

## Risks and open points
- The library build fetches third-party sources and takes a long time. If the network is blocked, use the
  source-release tarball path (`docs/getting_started/installation.md`).
- `PdfEditor` lacks line-drawing calls, which is why the raw PDF writer exists. Rust `docling-pdf` crates are not on
  crates.io and require the path dependency plus `DOCLING_PDF_LIB_DIR`.
- Rendering depends on the installed system fonts. The built-in Helvetica fixtures may substitute fonts, so tests must
  not assert on pixels.
- Rule conflict noted: `local-llm.md` lists two llama.cpp ports. It does not affect this project, since no LLM is used.
- The request names both `_input/` and `input/`. The rules define `input/`, so that is primary and `_input/` is accepted too.
- Wording of the last approval ("options 2 and 3") was read as feature approvals (extraction with JSON and CSV, and
  ruled-table detection), not as the sub-task numbers. All 10 sub-tasks remain in scope.
