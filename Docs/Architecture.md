# Architecture

The project builds docling-pdf from source and wraps it twice, in C++20 and in Rust. The two programs share one
command line and one output format, and a parity test keeps them equal.

## Flow

```mermaid
flowchart TD
    subgraph Setup
        ZIP[_source/docling-pdf-main.zip] -->|scripts/build_lib.sh| LIB[(docling-pdf<br/>.local/lib and include)]
    end
    subgraph Input
        I[input/ PDFs, read recursively]
        FX[fixtures: text, ruled table, edited<br/>generated when input/ has no PDF]
    end
    subgraph "C++ demo (cpp/)"
        CA[app.cpp: CLI and extraction]
        CC[core: structure, export, html, pdfwriter]
    end
    subgraph "Rust demo (rust/)"
        RA[dpdf-demo: CLI and extraction]
        RC[dpdf-core: structure, export, html, pdfwriter]
    end
    subgraph Output
        O[output/ YYYYmmdd_HHMMSS_name<br/>JSON, CSV, PNG, HTML report]
        IDX[output/index.html<br/>landing page]
    end
    subgraph Viewer
        MI[scripts/make_index.sh]
        SRV[scripts/start.sh<br/>python3 -m http.server]
        BR[Browser: run list + report pane]
    end
    I --> CA
    I --> RA
    FX --> CA
    FX --> RA
    LIB --> CA
    LIB --> RA
    CA --> CC --> O
    RA --> RC --> O
    P{{parity.rs}} -. compares .-> O
    O --> MI --> IDX
    IDX --> SRV --> BR
    O --> SRV
```

## Data flow of one PDF

```mermaid
flowchart LR
    PDF[PDF] --> PARSE[docling-pdf<br/>parse on worker threads]
    PARSE --> CELLS[words and lines with boxes]
    PARSE --> SH[shapes and shape lines]
    PARSE --> IM[images]
    PARSE --> META[info and PDF version]
    PARSE --> REND[render to RGB]
    CELLS --> POST[demo post-processing<br/>blocks and ruled tables]
    SH --> POST
    CELLS --> JSON[JSON]
    SH --> JSON
    IM --> JSON
    META --> JSON
    POST --> JSON
    CELLS --> CSV[CSV]
    SH --> CSV
    IM --> CSV
    POST --> CSV
    REND --> PNG[PNG]
    PNG --> HTML[HTML report<br/>base64 PNG and SVG overlay]
    JSON --> HTML
```

Everything left of the post-processing box is docling-pdf data. The post-processing is rule-based demo code, and
the output labels it `"source":"demo-postprocessing"` (see [PostProcessing.md](PostProcessing.md)).

## Components

| Component | C++ | Rust | Role |
|---|---|---|---|
| Data model | `model.hpp` | `model.rs` | Plain structs for documents, pages and cells |
| Extraction | `src/app.cpp` | `dpdf-demo/src/extract.rs` | Calls docling-pdf and fills the model (the only code that links the library) |
| Post-processing | `src/structure.cpp` | `dpdf-core/src/structure.rs` | Blocks and ruled tables |
| JSON, CSV | `json.hpp`, `csv.hpp`, `src/export.cpp` | `json.rs`, `csv.rs`, `export.rs` | Output formats ([JsonSchema.md](JsonSchema.md)) |
| PNG | `png.hpp` | `png.rs` | Dependency-free PNG encoder for the renders |
| HTML report | `src/html.cpp` | `html.rs` | Self-contained report, escaped text, no scripts |
| Raw PDF writer | `src/pdfwriter.cpp`, `src/fixture_content.cpp` | `pdfwriter.rs`, `fixture.rs` | Writes the ruled-table fixture (the library has no line drawing) |
| Fixtures | `generate_fixtures` in `app.cpp` | `dpdf-demo/src/fixtures.rs` | Text document, ruled table, edited document |
| CLI | `src/app.cpp`, `src/main.cpp` | `dpdf-demo/src/cli.rs`, `main.rs` | Commands, options and exit codes |
| Viewer landing page | `scripts/make_index.sh` (shared) | `scripts/make_index.sh` (shared) | Builds `output/index.html` from the reports found in `output/`; served by `scripts/start.sh` |

## Design decisions

- **Same output, two languages.** Every number, field and file name is shared. Only `generator` differs in the
  JSON, and the HTML names the implementation. `parity.rs` compares JSON, CSV and PNG on every test run.
- **Library-independent core.** Code that does not call docling-pdf (post-processing, formats, HTML, fixtures)
  lives in `dpdf_core` (C++) and `dpdf-core` (Rust), so it is unit tested without the library.
- **No external crates, no `unsafe` in our Rust code.** Only the docling-pdf crates from the zip are used.
- **No UI framework, no scripts in the pages.** The report and the landing page are static HTML with inline CSS.
  The landing page is a run list plus an `<iframe>` viewer (sandboxed, with a Content-Security-Policy), so "/" is a
  real page and not a directory listing. `scripts/start.sh` only serves `output/` on a local port.
- **UTC timestamps.** The Rust standard library has no local time zone, so both demos name files in UTC.
- **Only real capabilities.** docling-pdf has no layout analysis, table detection or OCR. The demo says so, and
  labels its own post-processing.

## Tests

| Layer | Where | Run by |
|---|---|---|
| Shell tests of the scripts and of the landing page | `tests/shell/` | `tests/run_tests.sh` |
| C++ core and library tests | `cpp/tests/` | `ctest` |
| Rust unit and integration tests | `rust/*/src`, `rust/dpdf-demo/tests/library.rs` | `cargo test --workspace` |
| C++ and Rust parity | `rust/dpdf-demo/tests/parity.rs` | `cargo test --workspace` (needs `cpp/build/dpdf-demo`) |
| Format and lint | `cargo fmt --check`, `cargo clippy -D warnings` | `tests/run_tests.sh` |
