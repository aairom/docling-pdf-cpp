# Post-processing: reading order and ruled tables

docling-pdf extracts **text cells, shapes, images and metadata**. It does **not** do layout analysis, table
detection or OCR. This demo adds a small, rule-based module on top of the extracted data so that the output is
easier to read. It is **not part of docling-pdf**, and every result is labelled `"source":"demo-postprocessing"`.

The module exists twice, with the same algorithm and the same constants:

- C++: `cpp/src/structure.cpp`, `cpp/include/dpdf/structure.hpp`
- Rust: `rust/dpdf-core/src/structure.rs`

On `input/2203.01017v2.pdf` and `input/2206.01062.pdf` the two implementations give byte-identical `structure`
output.

## Input and output

| Input (from docling-pdf) | Use |
|---|---|
| Line cells | Grouped into text blocks |
| Word cells | Placed into table cells |
| Shape lines | The horizontal and the vertical ruling lines, read with the docling-pdf `shape_lines` call (tolerance 0.5 pt) |

The result per page is a list of **blocks** (paragraph-like text, in reading order) and a list of **tables**
(rows × columns of text). See `Docs/JsonSchema.md` for the JSON fields.

## Algorithm

`analyze` runs table detection first, then groups the lines that are outside every table into blocks.

### 1. Ruled tables (`detect_tables`)

1. Take the horizontal and the vertical lines that docling-pdf reports through `shape_lines` (axis-aligned stroked
   segments, 0.5 pt tolerance). The module does not look at other shapes.
2. Join lines that touch (within `LINE_TOLERANCE = 1.5` pt) with a union-find. Each connected set is one grid.
3. Cluster the line positions of a grid into **edges**: distinct y values for rows, distinct x values for columns.
4. Accept the grid only if it has **at least 3 row edges and 3 column edges**, so the smallest table is 2 × 2.
5. Give each word to the grid cell that holds the word's centre.
6. Join the words of a cell in reading order.

### 2. Reading-order blocks (`group_blocks`)

1. Sort lines from top to bottom.
2. A line joins an existing block when it overlaps the block horizontally and the vertical gap is between
   `-0.5 × h` and `0.75 × h` (`h` is the line height). Otherwise it starts a new block.
3. Put the blocks in rows: blocks whose tops are within **2 pt** share a row.
4. Sort each row from left to right. The result is the reading order for single and multiple columns.

## Limits

State these limits whenever you show the output:

- **Ruled tables only.** A table without drawn lines is not found.
- **No merged cells.** A spanning cell is read as separate grid cells.
- **No tables across pages.** Each page is analysed alone.
- **Not rotation-aware.** On a page with `/Rotate` the lines are not reoriented. The rotated fixture
  (`edited_document.pdf`) gives no table and one block per page.
- **False positives.** Any grid of lines counts as a table, including figures and chart gridlines.
  Results on the real PDFs in `input/`:

  | File | Tables found | Remark |
  |---|---|---|
  | `2203.01017v2.pdf` | 12 | e.g. page 3: 10 × 7, page 5: 7 × 9 and others, page 12: 2 × 10, 5 × 14, 3 × 12. Several come from figure lines. |
  | `2206.01062.pdf` | 5 | Page 1 is a figure thumbnail: the 6 × 11 "table" there has mostly empty cells and is not a real table. |

- **No semantics.** There are no headers, captions, lists or formulas.

For real layout analysis, unruled tables, merged cells or scanned documents, use a model-based tool such as
Docling itself. This module is a demonstration of what can be built on docling-pdf cells, not a replacement.

## Use it

```bash
dpdf-demo structure input/report.pdf           # JSON on stdout
dpdf-demo report input/report.pdf --html       # JSON and HTML report, with blocks and tables
dpdf-demo demo                                 # also writes <name>_tables.csv
```

`structure` prints `{ "source": "demo-postprocessing", "pages": [ { "number", "blocks", "tables" } ] }`.

## Tests

- C++: eleven `structure: ...` tests in `cpp/tests/test_core.cpp`, plus an integration test on the ruled-table
  fixture.
- Rust: matching `#[test]` functions in `structure.rs` and an integration test in `rust/dpdf-demo/tests/`.
- The parity test compares the `structure` data of the demo PDFs between the two implementations.
