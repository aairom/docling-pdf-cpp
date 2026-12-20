# docling-pdf demo

A demonstration of [docling-pdf](https://github.com/docling-project/docling-pdf) (a native PDF parser with C++, Rust and
Python bindings), written twice: **C++20** and **Rust**. Both programs have the same command line, and they write
the same JSON, CSV and PNG files for the same PDF.

The library is built from the source zip `_source/docling-pdf-main.zip` by `scripts/build_lib.sh`.

## What it shows

Only what docling-pdf really does:

- text, word and line cells with their boxes, shapes (vector lines), images and document metadata;
- page rendering to PNG, and editing (rotate a page, stamp text, write and verify the new PDF);
- three generated fixture PDFs, used when `input/` has no PDF.

docling-pdf has **no layout analysis, no table detection and no OCR**. The demo adds a small rule-based
post-processing module (reading order and ruled tables). Its results are labelled
`"source":"demo-postprocessing"` and it has clear limits: see [Docs/PostProcessing.md](Docs/PostProcessing.md).

Each run also writes a self-contained **HTML report**: inline CSS, the page images as base64 PNG, an SVG overlay of
the word, line, shape, image and table boxes, and CSS-only toggles. It has no scripts and no external requests, and it
escapes all text from the PDF.

The local viewer (`scripts/start.sh`) opens a static landing page, `output/index.html`: a list of all runs and a
pane that shows the selected report. See the viewer section of [Docs/Quickstart.md](Docs/Quickstart.md).

## Architecture

```mermaid
flowchart LR
    ZIP[_source/docling-pdf-main.zip] -->|scripts/build_lib.sh| LIB[(docling-pdf in .local/)]
    IN[input/ PDFs, read recursively] --> CPP[C++ demo<br/>cpp/]
    IN --> RS[Rust demo<br/>rust/]
    LIB --> CPP
    LIB --> RS
    CPP --> OUT[output/<br/>JSON, CSV, PNG, HTML]
    RS --> OUT
    PAR{{Parity test}} -. compares .-> CPP
    PAR -. compares .-> RS
```

More detail is in [Docs/Architecture.md](Docs/Architecture.md).

## Workflow

```mermaid
sequenceDiagram
    participant U as User
    participant S as scripts/
    participant D as dpdf-demo (C++ or Rust)
    participant L as docling-pdf
    U->>S: build_lib.sh (once)
    S-->>U: library installed in .local/
    U->>S: run_demos.sh
    S->>D: demo --input input --out output
    D->>L: open PDF, read cells, shapes, images, render
    L-->>D: data
    D->>D: ruled tables and reading order (demo post-processing)
    D-->>U: output/YYYYmmdd_HHMMSS_name.json, .csv, .png, report.html
```

## Quick start

```bash
scripts/build_lib.sh        # once: builds docling-pdf into .local/ (needs cmake, git, unzip, network)
scripts/run_demos.sh        # C++ and Rust demo on input/ (fixtures when input/ has no PDF)
scripts/start.sh            # optional: viewer for output/ on APP_HOST:APP_PORT (landing page + reports)
bash tests/run_tests.sh     # all tests
```

Full steps, the commands and the output files are in [Docs/Quickstart.md](Docs/Quickstart.md).

## Project layout

| Path | Content |
|---|---|
| `cpp/` | C++20 demo: `include/dpdf`, `src`, `tests`, `CMakeLists.txt` |
| `rust/` | Cargo workspace: `dpdf-core` (library-independent code) and `dpdf-demo` (docling-pdf and the CLI) |
| `scripts/` | `build_lib.sh`, `run_demos.sh`, `make_index.sh`, `start.sh`, `stop.sh`, `cleanup.sh` |
| `tests/` | `run_tests.sh` (the single test entry point) and the shell tests |
| `Docs/` | [Quickstart](Docs/Quickstart.md), [Architecture](Docs/Architecture.md), [JsonSchema](Docs/JsonSchema.md), [PostProcessing](Docs/PostProcessing.md) |
| `input/`, `output/` | PDFs to read, and the timestamped results (their content is not committed) |

## Configuration

Settings come from `.env`; `.env.example` lists every variable. Nothing is hard-coded, and port 5000 is never used
(it belongs to AirDrop on macOS).

## License

MIT. See [LICENSE](LICENSE). docling-pdf, which this demo builds and calls, is also MIT licensed.
