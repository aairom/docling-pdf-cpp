# Output formats

The C++ and the Rust demo write the same JSON and CSV for the same PDF. The only difference is the `generator`
field. The parity test (`rust/dpdf-demo/tests/parity.rs`) checks this on every test run.

Every file is written to `output/` as `YYYYmmdd_HHMMSS_<name>.<ext>` (the time is UTC). An existing file is never overwritten: a
second file with the same name gets `_2`, `_3`, ... before the extension.

## Conventions

| Topic | Rule |
|---|---|
| Version | `schema_version` is `1`. A breaking change raises it. |
| Units | PDF points (1/72 inch). `y` grows upwards: `(x0, y0)` is the bottom-left corner. |
| Boxes | `[x0, y0, x1, y1]`. |
| Numbers | At most 3 decimals, no trailing zeros, `-0` is written `0`, NaN and infinity are written `0`. |
| Text | UTF-8, JSON-escaped (`\"`, `\\`, `\n`, `\t`, control characters as `\u00XX`). |
| Excluded | Timings and PNG data are not part of the JSON, so two runs give the same text. |
| Order | Pages by number, `info` keys sorted, cells in the order docling-pdf returns them. |

## JSON document (one per PDF)

```json
{
  "schema_version": 1,
  "generator": "dpdf-demo-cpp",
  "file": "ruled_table.pdf",
  "library_version": "0.1.0",
  "pdf_version": "1.4",
  "page_count": 1,
  "info": { "Producer": "..." },
  "pages": [
    {
      "number": 1,
      "ok": true,
      "width": 612, "height": 792, "rotation": 0,
      "char_count": 120,
      "text": "Inventory\n...",
      "words":  [ { "text": "Inventory", "box": [72, 740, 130.5, 754] } ],
      "lines":  [ { "text": "Inventory", "box": [72, 740, 130.5, 754] } ],
      "shapes": [ { "box": [72, 680, 522, 680], "line_width": 1 } ],
      "images": [ { "box": [0, 0, 100, 100], "width": 64, "height": 64, "visible": true } ],
      "structure": {
        "source": "demo-postprocessing",
        "blocks": [ { "box": [72, 712, 250, 724], "text": "Stock levels by product." } ],
        "tables": [ { "box": [72, 560, 522, 680], "rows": 4, "cols": 3,
                      "cells": [ ["Product", "Units", "Price"] ] } ]
      }
    }
  ]
}
```

| Field | Type | Meaning |
|---|---|---|
| `generator` | string | `dpdf-demo-cpp` or `dpdf-demo-rust`. The only field that differs between the two demos. |
| `file` | string | File name of the PDF, without folders. |
| `library_version` | string | Version of docling-pdf that parsed the file. |
| `pdf_version` | string | PDF header version. |
| `page_count` | integer | Pages in the document. |
| `info` | object | The document `/Info` dictionary, sorted by key. |
| `pages[].ok` | boolean | `false` when this page failed; the page then has only `number`, `ok` and `error`. |
| `pages[].rotation` | integer | `/Rotate` applied by the decoder: 0, 90, 180 or 270. |
| `pages[].char_count` | integer | Number of character cells. |
| `words`, `lines` | array | Word and line cells from docling-pdf. |
| `shapes` | array | Vector shapes with their bounding box and line width. |
| `images` | array | Images with box, pixel size and visibility. |
| `structure` | object | **Demo post-processing, not docling-pdf output** (see `Docs/PostProcessing.md`). `source` says so. |

### A document that cannot be loaded

The document has only `schema_version`, `generator`, `file`, `library_version` and `error`. Pages are absent.

```json
{ "schema_version": 1, "generator": "dpdf-demo-rust", "file": "x.pdf", "library_version": "0.1.0",
  "error": "could not open file: x.pdf" }
```

### A page that failed

```json
{ "number": 3, "ok": false, "error": "message from docling-pdf" }
```

## CSV files

RFC 4180: comma separated, a field with a comma, quote or line break is quoted and `"` is doubled, rows end with
`LF`, the first row is the header. Failed pages are skipped.

| File suffix | Columns |
|---|---|
| `_words.csv`, `_lines.csv` | `page_number,text,x0,y0,x1,y1` |
| `_shapes.csv` | `page_number,x0,y0,x1,y1,line_width` |
| `_images.csv` | `page_number,x0,y0,x1,y1,width,height,visible` |
| `_tables.csv` | `page_number,table,row,col,text` (`table`, `row`, `col` start at 0) |
| `batch_summary.csv` | `file,pages,words,lines,shapes,images,tables,error` |

## The `cells --format json` and `structure` commands

`cells --format json` prints an array of `{ "page_number", "text", "box" }`. `structure` prints
`{ "source": "demo-postprocessing", "pages": [ { "number", "blocks": [text], "tables": [ { "rows", "cols", "cells" } ] } ] }`.

## Parity test

`rust/dpdf-demo/tests/parity.rs` generates the demo PDFs, runs `demo` with both binaries on them and compares
every file of the two output folders:

- JSON and CSV: equal after replacing `generator`; numbers may differ by at most `0.0005`.
- PNG: byte-identical.
- The ruled-table PDF written by the raw PDF writer of each language: byte-identical.
- HTML is not compared (it names the implementation).

The test skips with a message when the C++ binary has not been built (`scripts/build_lib.sh`, then
`tests/run_tests.sh`). Set `DPDF_CPP_BIN` to use another binary.
