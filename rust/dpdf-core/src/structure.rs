//! DEMO POST-PROCESSING (not part of docling-pdf): reading order and ruled tables, built only from the
//! primitives the library provides (line cells, word cells and stroked shape lines).
//!
//! Reading order: line cells are grouped into blocks by vertical proximity and horizontal overlap, and the
//! blocks are ordered top to bottom, left to right within a row.
//! Ruled tables: horizontal and vertical stroked lines that touch form a grid; each word is assigned to the
//! grid cell that holds its centre.
//! Limits (see `Docs/PostProcessing.md`): ruled tables only, no merged cells, no rotated pages.

use crate::model::{BBox, Block, Cell, Structure, Table};
use std::cmp::Ordering;

/// Tolerance in PDF points for "the same line" and "touching lines".
pub const LINE_TOLERANCE: f64 = 1.5;

/// Sorted cluster centres: values within `tol` of the previous value fall into one cluster, a cluster is
/// represented by its mean. Returns the means in ascending order.
pub fn cluster(values: &[f64], tol: f64) -> Vec<f64> {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let mut centres = Vec::new();
    let (mut sum, mut count, mut last) = (0.0, 0usize, 0.0);
    for v in sorted {
        if count > 0 && v - last > tol {
            centres.push(sum / count as f64);
            sum = 0.0;
            count = 0;
        }
        sum += v;
        count += 1;
        last = v;
    }
    if count > 0 {
        centres.push(sum / count as f64);
    }
    centres
}

/// Words of one table cell as a single string: words are put into text lines (centre within half a word
/// height of the line's first word), lines top to bottom, words left to right, everything joined by a space.
fn join_words(mut words: Vec<&Cell>) -> String {
    words.sort_by(|a, b| {
        if a.bbox.cy() != b.bbox.cy() {
            b.bbox.cy().total_cmp(&a.bbox.cy())
        } else {
            a.bbox.x0.total_cmp(&b.bbox.x0)
        }
    });
    let mut out = String::new();
    let mut i = 0;
    while i < words.len() {
        let reference = words[i].bbox.cy();
        let limit = 0.5 * words[i].bbox.height();
        let mut row: Vec<&Cell> = Vec::new();
        while i < words.len() && (words[i].bbox.cy() - reference).abs() <= limit {
            row.push(words[i]);
            i += 1;
        }
        row.sort_by(|a, b| a.bbox.x0.total_cmp(&b.bbox.x0));
        for w in row {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(&w.text);
        }
    }
    out
}

/// Index of the interval `[edges[k], edges[k+1])` that holds `v`, if any.
fn interval_index(edges: &[f64], v: f64) -> Option<usize> {
    (0..edges.len().saturating_sub(1)).find(|&k| v >= edges[k] && v < edges[k + 1])
}

struct UnionFind {
    parent: Vec<usize>,
}

impl UnionFind {
    fn new(n: usize) -> UnionFind {
        UnionFind {
            parent: (0..n).collect(),
        }
    }
    fn find(&mut self, mut x: usize) -> usize {
        while self.parent[x] != x {
            self.parent[x] = self.parent[self.parent[x]];
            x = self.parent[x];
        }
        x
    }
    fn join(&mut self, a: usize, b: usize) {
        let (ra, rb) = (self.find(a), self.find(b));
        self.parent[ra] = rb;
    }
}

/// Groups text lines into blocks and returns them in reading order.
pub fn group_blocks(lines: &[Cell]) -> Vec<Block> {
    let mut sorted: Vec<&Cell> = lines.iter().collect();
    sorted.sort_by(|a, b| {
        b.bbox
            .y1
            .total_cmp(&a.bbox.y1)
            .then(a.bbox.x0.total_cmp(&b.bbox.x0))
            .then_with(|| a.text.cmp(&b.text))
    });

    let mut blocks: Vec<Block> = Vec::new();
    for line in sorted {
        let h = line.bbox.height();
        let mut best: Option<(usize, f64)> = None;
        for (idx, b) in blocks.iter().enumerate() {
            let overlap = b.bbox.x1.min(line.bbox.x1) - b.bbox.x0.max(line.bbox.x0);
            if overlap <= 0.0 {
                continue;
            }
            let gap = b.bbox.y0 - line.bbox.y1; // empty space between the block and the line
            if gap > 0.75 * h || gap < -0.5 * h {
                continue;
            }
            if best.map_or(true, |(_, g)| gap.abs() < g.abs()) {
                best = Some((idx, gap));
            }
        }
        match best {
            None => blocks.push(Block {
                bbox: line.bbox,
                lines: vec![line.text.clone()],
            }),
            Some((idx, _)) => {
                let b = &mut blocks[idx];
                b.lines.push(line.text.clone());
                b.bbox.x0 = b.bbox.x0.min(line.bbox.x0);
                b.bbox.y0 = b.bbox.y0.min(line.bbox.y0);
                b.bbox.x1 = b.bbox.x1.max(line.bbox.x1);
                b.bbox.y1 = b.bbox.y1.max(line.bbox.y1);
            }
        }
    }

    // Reading order: rows of blocks whose tops are close, top to bottom; inside a row left to right.
    // `sort_by` is stable, like the C++ code needs it to be for equal keys.
    blocks.sort_by(|a, b| {
        b.bbox
            .y1
            .total_cmp(&a.bbox.y1)
            .then(a.bbox.x0.total_cmp(&b.bbox.x0))
    });
    let mut ordered = Vec::with_capacity(blocks.len());
    let mut i = 0;
    while i < blocks.len() {
        let top = blocks[i].bbox.y1;
        let mut j = i;
        while j < blocks.len() && top - blocks[j].bbox.y1 <= 2.0 {
            j += 1;
        }
        blocks[i..j].sort_by(|a, b| a.bbox.x0.total_cmp(&b.bbox.x0));
        ordered.extend(blocks[i..j].iter().cloned());
        i = j;
    }
    ordered
}

/// Finds ruled tables. `horizontal` and `vertical` are stroked axis-aligned segments.
pub fn detect_tables(
    horizontal: &[BBox],
    vertical: &[BBox],
    words: &[Cell],
    tol: f64,
) -> Vec<Table> {
    let (nh, nv) = (horizontal.len(), vertical.len());
    let mut tables = Vec::new();
    if nh < 3 || nv < 3 {
        return tables; // a 2x2 grid needs three lines each way
    }

    // Lines that touch belong to one grid.
    let mut uf = UnionFind::new(nh + nv);
    for (i, h) in horizontal.iter().enumerate() {
        let y = (h.y0 + h.y1) / 2.0;
        for (j, v) in vertical.iter().enumerate() {
            let x = (v.x0 + v.x1) / 2.0;
            if x >= h.x0 - tol && x <= h.x1 + tol && y >= v.y0 - tol && y <= v.y1 + tol {
                uf.join(i, nh + j);
            }
        }
    }

    // Components in order of their first line, so the output is deterministic.
    let mut roots: Vec<usize> = Vec::new();
    for k in 0..nh + nv {
        let r = uf.find(k);
        if !roots.contains(&r) {
            roots.push(r);
        }
    }

    for root in roots {
        let mut ys = Vec::new();
        let mut xs = Vec::new();
        for (i, h) in horizontal.iter().enumerate() {
            if uf.find(i) == root {
                ys.push((h.y0 + h.y1) / 2.0);
            }
        }
        for (j, v) in vertical.iter().enumerate() {
            if uf.find(nh + j) == root {
                xs.push((v.x0 + v.x1) / 2.0);
            }
        }
        let rows_asc = cluster(&ys, tol); // ascending y
        let col_edges = cluster(&xs, tol);
        if rows_asc.len() < 3 || col_edges.len() < 3 {
            continue; // fewer than 2 rows or 2 columns
        }
        let rows = rows_asc.len() - 1;
        let cols = col_edges.len() - 1;
        let bbox = BBox::new(col_edges[0], rows_asc[0], col_edges[cols], rows_asc[rows]);

        let mut buckets: Vec<Vec<Vec<&Cell>>> = vec![vec![Vec::new(); cols]; rows];
        for w in words {
            let (Some(c), Some(r_asc)) = (
                interval_index(&col_edges, w.bbox.cx()),
                interval_index(&rows_asc, w.bbox.cy()),
            ) else {
                continue;
            };
            buckets[rows - 1 - r_asc][c].push(w);
        }
        let cells = buckets
            .into_iter()
            .map(|row| row.into_iter().map(join_words).collect())
            .collect();
        tables.push(Table {
            bbox,
            rows,
            cols,
            cells,
        });
    }

    // Report tables top to bottom, then left to right (stable, like the C++ code).
    tables.sort_by(|a, b| -> Ordering {
        b.bbox
            .y1
            .total_cmp(&a.bbox.y1)
            .then(a.bbox.x0.total_cmp(&b.bbox.x0))
    });
    tables
}

/// Tables first, then the blocks of the lines outside every table.
pub fn analyze(
    lines: &[Cell],
    words: &[Cell],
    horizontal: &[BBox],
    vertical: &[BBox],
) -> Structure {
    let tables = detect_tables(horizontal, vertical, words, LINE_TOLERANCE);
    let outside: Vec<Cell> = lines
        .iter()
        .filter(|l| {
            !tables
                .iter()
                .any(|t| t.bbox.contains(l.bbox.cx(), l.bbox.cy()))
        })
        .cloned()
        .collect();
    Structure {
        blocks: group_blocks(&outside),
        tables,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(t: &str, x0: f64, y0: f64, x1: f64, y1: f64) -> Cell {
        Cell::new(t, BBox::new(x0, y0, x1, y1))
    }

    /// A 2 x 2 grid: x = 100, 200, 300 ; y = 500, 450, 400 (rows from the top)
    fn grid() -> (Vec<BBox>, Vec<BBox>) {
        let h = [500.0, 450.0, 400.0]
            .iter()
            .map(|&y| BBox::new(100.0, y, 300.0, y))
            .collect();
        let v = [100.0, 200.0, 300.0]
            .iter()
            .map(|&x| BBox::new(x, 400.0, x, 500.0))
            .collect();
        (h, v)
    }

    #[test]
    fn cluster_merges_nearby_values() {
        let c = cluster(&[10.0, 10.5, 50.0, 49.5, 100.0], 1.5);
        assert_eq!(c.len(), 3);
        assert!((c[0] - 10.25).abs() < 1e-9);
        assert!((c[1] - 49.75).abs() < 1e-9);
        assert!((c[2] - 100.0).abs() < 1e-9);
        assert!(cluster(&[], 1.0).is_empty());
    }

    #[test]
    fn lines_of_one_paragraph_form_one_block_and_a_distant_line_a_second() {
        let lines = [
            word("first", 72.0, 700.0, 200.0, 712.0),
            word("second", 72.0, 686.0, 210.0, 698.0),
            word("third", 72.0, 400.0, 150.0, 412.0),
        ];
        let blocks = group_blocks(&lines);
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[0].text(), "first\nsecond");
        assert_eq!(blocks[1].text(), "third");
    }

    #[test]
    fn two_columns_are_read_left_column_first_when_tops_are_equal() {
        let lines = [
            word("right", 320.0, 700.0, 500.0, 712.0),
            word("left", 72.0, 700.0, 250.0, 712.0),
        ];
        let blocks = group_blocks(&lines);
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[0].lines[0], "left");
        assert_eq!(blocks[1].lines[0], "right");
    }

    #[test]
    fn no_lines_give_no_blocks() {
        assert!(group_blocks(&[]).is_empty());
    }

    #[test]
    fn a_2x2_ruled_grid_becomes_a_table_with_the_words_in_the_right_cells() {
        let (h, v) = grid();
        let words = [
            word("A", 110.0, 470.0, 120.0, 480.0),
            word("B", 210.0, 470.0, 220.0, 480.0),
            word("C", 110.0, 420.0, 120.0, 430.0),
            word("D", 210.0, 420.0, 220.0, 430.0),
            word("outside", 400.0, 470.0, 450.0, 480.0),
        ];
        let tables = detect_tables(&h, &v, &words, LINE_TOLERANCE);
        assert_eq!(tables.len(), 1);
        assert_eq!((tables[0].rows, tables[0].cols), (2, 2));
        assert_eq!(tables[0].cells, vec![vec!["A", "B"], vec!["C", "D"]]);
        assert!((tables[0].bbox.x0 - 100.0).abs() < 1e-9);
        assert!((tables[0].bbox.y1 - 500.0).abs() < 1e-9);
    }

    #[test]
    fn several_words_in_one_cell_are_joined_in_reading_order() {
        let (h, v) = grid();
        let words = [
            word("world", 140.0, 470.0, 180.0, 480.0),
            word("Hello", 105.0, 470.0, 135.0, 480.0),
            word("again", 105.0, 455.0, 135.0, 465.0),
        ];
        let tables = detect_tables(&h, &v, &words, LINE_TOLERANCE);
        assert_eq!(tables.len(), 1);
        assert_eq!(tables[0].cells[0][0], "Hello world again");
    }

    #[test]
    fn near_duplicate_lines_are_merged() {
        let (mut h, mut v) = grid();
        h.push(BBox::new(100.0, 500.4, 300.0, 500.4));
        v.push(BBox::new(200.5, 400.0, 200.5, 500.0));
        let tables = detect_tables(&h, &v, &[], LINE_TOLERANCE);
        assert_eq!(tables.len(), 1);
        assert_eq!((tables[0].rows, tables[0].cols), (2, 2));
    }

    #[test]
    fn fewer_than_three_lines_in_a_direction_is_not_a_table() {
        let h = [
            BBox::new(0.0, 10.0, 100.0, 10.0),
            BBox::new(0.0, 20.0, 100.0, 20.0),
        ];
        let v = [
            BBox::new(0.0, 10.0, 0.0, 20.0),
            BBox::new(50.0, 10.0, 50.0, 20.0),
            BBox::new(100.0, 10.0, 100.0, 20.0),
        ];
        assert!(detect_tables(&h, &v, &[], LINE_TOLERANCE).is_empty());
    }

    #[test]
    fn lines_that_do_not_touch_are_separate_and_too_small_to_be_tables() {
        let h = [
            BBox::new(0.0, 10.0, 100.0, 10.0),
            BBox::new(0.0, 20.0, 100.0, 20.0),
            BBox::new(0.0, 30.0, 100.0, 30.0),
        ];
        let v = [
            BBox::new(500.0, 10.0, 500.0, 30.0),
            BBox::new(600.0, 10.0, 600.0, 30.0),
            BBox::new(700.0, 10.0, 700.0, 30.0),
        ];
        assert!(detect_tables(&h, &v, &[], LINE_TOLERANCE).is_empty());
    }

    #[test]
    fn two_separate_tables_are_found_top_to_bottom() {
        let (mut h, mut v) = grid(); // lower table at y 400..500
        for y in [700.0, 650.0, 600.0] {
            h.push(BBox::new(100.0, y, 300.0, y));
        }
        for x in [100.0, 200.0, 300.0] {
            v.push(BBox::new(x, 600.0, x, 700.0));
        }
        let tables = detect_tables(&h, &v, &[], LINE_TOLERANCE);
        assert_eq!(tables.len(), 2);
        assert!(tables[0].bbox.y1 > tables[1].bbox.y1);
    }

    #[test]
    fn analyze_keeps_table_text_out_of_the_reading_order_blocks() {
        let (h, v) = grid();
        let words = [word("A", 110.0, 470.0, 120.0, 480.0)];
        let lines = [
            word("A", 110.0, 470.0, 120.0, 480.0),
            word("Body text", 100.0, 600.0, 200.0, 612.0),
        ];
        let s = analyze(&lines, &words, &h, &v);
        assert_eq!(s.tables.len(), 1);
        assert_eq!(s.blocks.len(), 1);
        assert_eq!(s.blocks[0].text(), "Body text");
    }
}
