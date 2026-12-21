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

The local viewer (`scripts/start.sh`) opens a landing page, `output/index.html`: an **upload form** for PDFs, a list of
all runs, and a pane that shows the selected report. An uploaded PDF is validated (type, size, `%PDF-` content),
stored in `input/uploads/` (private file mode, never overwritten), analysed with the same demo command as any other
input, and its report opens in the pane. The server is `scripts/viewer_server.py`, Python standard library only. It
listens on `127.0.0.1` by default and has no login, so keep it on a local address. See the viewer section of
[Docs/Quickstart.md](Docs/Quickstart.md).

## PDF Digestion Pipeline

The animated diagram below illustrates the end-to-end PDF digestion process implemented in `docling-pdf-cpp` across its native C++20 and Rust engines:

![docling-pdf PDF Digestion Pipeline](Docs/docling-pdf-pipeline.gif)

You can also open the standalone [Pipeline Viewer HTML](pipeline_viewer.html) directly in any web browser for an interactive display with step breakdowns.

### Processing Stages:

1. **PDF Ingestion & Validation**: Raw binary stream loading, header/xref verification, security checks, and multi-page indexing.
2. **Native Element Extraction (`docling-pdf`)**: Low-level discovery of word & line cells with bounding boxes, shape vector lines (`shape_lines`), and raster image streams.
3. **Ruled Table Detection (Post-Processing)**: Union-Find connectivity clustering of vector lines touching within tolerance (1.5 pt), row/column edge detection ($\ge 2 \times 2$), and word cell allocation.
4. **Reading-Order Block Grouping**: Top-to-bottom line sorting, vertical gap overlap heuristics ($-0.5 \times h$ to $+0.75 \times h$), 2 pt row clustering, and multi-column left-to-right sorting.
5. **High-Fidelity Rendering & PNG Encoding**: Viewport rasterization at configured DPI with pure C++/Rust dependency-free Deflate PNG encoder.
6. **Multi-Format Serialization**: Exporting structured JSON (schema v1.0), CSV summaries, and standalone HTML reports with inline base64 PNG and interactive SVG toggle overlays.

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
scripts/start.sh            # optional: viewer on APP_HOST:APP_PORT (PDF upload, run list, reports)
bash tests/run_tests.sh     # all tests
```

Full steps, the commands and the output files are in [Docs/Quickstart.md](Docs/Quickstart.md).

## Project layout

| Path | Content |
|---|---|
| `cpp/` | C++20 demo: `include/dpdf`, `src`, `tests`, `CMakeLists.txt` |
| `rust/` | Cargo workspace: `dpdf-core` (library-independent code) and `dpdf-demo` (docling-pdf and the CLI) |
| `scripts/` | `build_lib.sh`, `run_demos.sh`, `make_index.sh`, `viewer_server.py`, `start.sh`, `stop.sh`, `cleanup.sh` |
| `tests/` | `run_tests.sh` (the single test entry point), the shell tests and the Python tests of the viewer server |
| `Docs/` | [Quickstart](Docs/Quickstart.md), [Architecture](Docs/Architecture.md), [JsonSchema](Docs/JsonSchema.md), [PostProcessing](Docs/PostProcessing.md), [Functional description](Docs/Functional-Description.html) and [Technical specification](Docs/Technical-Specification.html) of the upload feature and the font scaling (open in a browser) |
| `input/`, `output/` | PDFs to read (uploads go to `input/uploads/`), and the timestamped results (their content is not committed) |

## Configuration

Settings come from `.env`; `.env.example` lists every variable (`APP_HOST`, `APP_PORT`, `VIEWER_MAX_UPLOAD_MB`,
`VIEWER_TIMEOUT_S`, `VIEWER_DEMO_BIN`, ...). Nothing is hard-coded, and port 5000 is never used (it belongs to
AirDrop on macOS).

## License

MIT. See [LICENSE](LICENSE). docling-pdf, which this demo builds and calls, is also MIT licensed.
