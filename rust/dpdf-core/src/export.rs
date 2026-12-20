//! JSON and CSV export of the extracted data (no docling-pdf types). The output is the same text as the C++
//! demo writes, apart from the `generator` field. Schema: `Docs/JsonSchema.md`.

use crate::csv;
use crate::json::{self, Writer};
use crate::model::{BBox, Cell, DocData};

pub const SCHEMA_VERSION: i64 = 1;

fn num(v: f64) -> String {
    json::number(v)
}

fn write_bbox(w: &mut Writer, b: &BBox) {
    w.bbox(b.x0, b.y0, b.x1, b.y1);
}

fn write_cells(w: &mut Writer, cells: &[Cell]) {
    w.begin_array();
    for c in cells {
        w.begin_object().key("text").value_str(&c.text).key("box");
        write_bbox(w, &c.bbox);
        w.end_object();
    }
    w.end_array();
}

/// One JSON document per PDF. `generator` names the implementation. Timings and PNG data are left out so the
/// C++ and Rust documents of the same PDF are identical.
pub fn to_json(doc: &DocData, generator: &str) -> String {
    let mut w = Writer::new();
    w.begin_object();
    w.key("schema_version").value_int(SCHEMA_VERSION);
    w.key("generator").value_str(generator);
    w.key("file").value_str(&doc.file);
    w.key("library_version").value_str(&doc.library_version);
    if !doc.error.is_empty() {
        w.key("error").value_str(&doc.error);
        w.end_object();
        return w.into_string();
    }
    w.key("pdf_version").value_str(&doc.pdf_version);
    w.key("page_count").value_int(i64::from(doc.page_count));
    w.key("info").begin_object();
    for (k, v) in &doc.info {
        w.key(k).value_str(v);
    }
    w.end_object();
    w.key("pages").begin_array();
    for p in &doc.pages {
        w.begin_object();
        w.key("number").value_int(i64::from(p.number));
        w.key("ok").value_bool(p.ok);
        if !p.ok {
            w.key("error").value_str(&p.error);
            w.end_object();
            continue;
        }
        w.key("width").value_f64(p.width);
        w.key("height").value_f64(p.height);
        w.key("rotation").value_int(i64::from(p.rotation));
        w.key("char_count").value_int(p.char_count as i64);
        w.key("text").value_str(&p.text);
        w.key("words");
        write_cells(&mut w, &p.words);
        w.key("lines");
        write_cells(&mut w, &p.lines);
        w.key("shapes").begin_array();
        for s in &p.shapes {
            w.begin_object().key("box");
            write_bbox(&mut w, &s.bbox);
            w.key("line_width").value_f64(s.line_width).end_object();
        }
        w.end_array();
        w.key("images").begin_array();
        for im in &p.images {
            w.begin_object().key("box");
            write_bbox(&mut w, &im.bbox);
            w.key("width").value_int(i64::from(im.width));
            w.key("height").value_int(i64::from(im.height));
            w.key("visible").value_bool(im.visible).end_object();
        }
        w.end_array();
        w.key("structure").begin_object();
        w.key("source").value_str("demo-postprocessing");
        w.key("blocks").begin_array();
        for b in &p.structure.blocks {
            w.begin_object().key("box");
            write_bbox(&mut w, &b.bbox);
            w.key("text").value_str(&b.text()).end_object();
        }
        w.end_array();
        w.key("tables").begin_array();
        for t in &p.structure.tables {
            w.begin_object().key("box");
            write_bbox(&mut w, &t.bbox);
            w.key("rows").value_int(t.rows as i64);
            w.key("cols").value_int(t.cols as i64);
            w.key("cells").begin_array();
            for row in &t.cells {
                w.begin_array();
                for c in row {
                    w.value_str(c);
                }
                w.end_array();
            }
            w.end_array().end_object();
        }
        w.end_array();
        w.end_object(); // structure
        w.end_object(); // page
    }
    w.end_array();
    w.end_object();
    w.into_string()
}

/// Words or lines as CSV: a header row and then one row per cell, `page_number` first. Failed pages are
/// skipped.
pub fn csv_cells(doc: &DocData, lines: bool) -> String {
    let mut out = csv::row(&["page_number", "text", "x0", "y0", "x1", "y1"]);
    for p in doc.pages.iter().filter(|p| p.ok) {
        let cells = if lines { &p.lines } else { &p.words };
        for c in cells {
            out.push_str(&csv::row(&[
                p.number.to_string(),
                c.text.clone(),
                num(c.bbox.x0),
                num(c.bbox.y0),
                num(c.bbox.x1),
                num(c.bbox.y1),
            ]));
        }
    }
    out
}

pub fn csv_shapes(doc: &DocData) -> String {
    let mut out = csv::row(&["page_number", "x0", "y0", "x1", "y1", "line_width"]);
    for p in doc.pages.iter().filter(|p| p.ok) {
        for s in &p.shapes {
            out.push_str(&csv::row(&[
                p.number.to_string(),
                num(s.bbox.x0),
                num(s.bbox.y0),
                num(s.bbox.x1),
                num(s.bbox.y1),
                num(s.line_width),
            ]));
        }
    }
    out
}

pub fn csv_images(doc: &DocData) -> String {
    let mut out = csv::row(&[
        "page_number",
        "x0",
        "y0",
        "x1",
        "y1",
        "width",
        "height",
        "visible",
    ]);
    for p in doc.pages.iter().filter(|p| p.ok) {
        for im in &p.images {
            out.push_str(&csv::row(&[
                p.number.to_string(),
                num(im.bbox.x0),
                num(im.bbox.y0),
                num(im.bbox.x1),
                num(im.bbox.y1),
                im.width.to_string(),
                im.height.to_string(),
                im.visible.to_string(),
            ]));
        }
    }
    out
}

/// One row per table cell: `page_number,table,row,col,text`.
pub fn csv_tables(doc: &DocData) -> String {
    let mut out = csv::row(&["page_number", "table", "row", "col", "text"]);
    for p in doc.pages.iter().filter(|p| p.ok) {
        for (ti, t) in p.structure.tables.iter().enumerate() {
            for r in 0..t.rows {
                for c in 0..t.cols {
                    out.push_str(&csv::row(&[
                        p.number.to_string(),
                        ti.to_string(),
                        r.to_string(),
                        c.to_string(),
                        t.cells[r][c].clone(),
                    ]));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ImageItem, PageData, Shape, Table};

    fn sample_doc() -> DocData {
        let mut p = PageData {
            number: 1,
            width: 612.0,
            height: 792.0,
            char_count: 3,
            text: "a,b\n".into(),
            ..PageData::default()
        };
        let cell = Cell::new("a,b", BBox::new(1.0, 2.0, 3.0, 4.0));
        p.words.push(cell.clone());
        p.lines.push(cell);
        p.shapes.push(Shape {
            bbox: BBox::new(0.0, 0.0, 10.0, 0.0),
            line_width: 1.5,
        });
        p.images.push(ImageItem {
            bbox: BBox::new(0.0, 0.0, 5.0, 5.0),
            width: 8,
            height: 8,
            visible: true,
        });
        p.structure.tables.push(Table {
            bbox: BBox::default(),
            rows: 1,
            cols: 2,
            cells: vec![vec!["x".into(), "y".into()]],
        });
        DocData {
            file: "s.pdf".into(),
            library_version: "0.1.0".into(),
            pdf_version: "1.4".into(),
            page_count: 1,
            error: String::new(),
            info: vec![("Title".into(), "T".into())],
            pages: vec![p],
        }
    }

    #[test]
    fn json_has_the_schema_version_generator_and_page_data() {
        let j = to_json(&sample_doc(), "test");
        assert!(j.contains("\"schema_version\":1"));
        assert!(j.contains("\"generator\":\"test\""));
        assert!(j.contains("\"source\":\"demo-postprocessing\""));
        assert!(j.contains("\"text\":\"a,b\\n\""));
        assert!(j.contains("\"cells\":[[\"x\",\"y\"]]"));
    }

    #[test]
    fn json_reports_a_document_error_and_a_page_error() {
        let bad = DocData {
            file: "bad.pdf".into(),
            error: "no such file".into(),
            ..DocData::default()
        };
        assert!(to_json(&bad, "t").contains("\"error\":\"no such file\""));
        let mut d = sample_doc();
        d.pages[0].ok = false;
        d.pages[0].error = "boom".into();
        let j = to_json(&d, "t");
        assert!(j.contains("\"ok\":false"));
        assert!(j.contains("\"error\":\"boom\""));
    }

    #[test]
    fn csv_files_have_a_header_page_number_first_and_quote_fields() {
        let d = sample_doc();
        assert_eq!(
            csv_cells(&d, false),
            "page_number,text,x0,y0,x1,y1\n1,\"a,b\",1,2,3,4\n"
        );
        assert_eq!(
            csv_shapes(&d),
            "page_number,x0,y0,x1,y1,line_width\n1,0,0,10,0,1.5\n"
        );
        assert_eq!(
            csv_images(&d),
            "page_number,x0,y0,x1,y1,width,height,visible\n1,0,0,5,5,8,8,true\n"
        );
        assert_eq!(
            csv_tables(&d),
            "page_number,table,row,col,text\n1,0,0,0,x\n1,0,0,1,y\n"
        );
    }

    #[test]
    fn csv_skips_failed_pages_but_keeps_the_header() {
        let mut d = sample_doc();
        d.pages[0].ok = false;
        assert_eq!(csv_cells(&d, true), "page_number,text,x0,y0,x1,y1\n");
    }
}
