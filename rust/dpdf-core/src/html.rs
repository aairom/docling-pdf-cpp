//! Static HTML report: one self-contained file, no scripts and no external requests. Every PDF-derived string
//! is escaped. The page render is embedded as a base64 PNG and the detected boxes are drawn as an inline SVG.
//! The markup is the one of the C++ demo.

use crate::json::number;
use crate::model::{BBox, DocData, PageData};
use crate::png::base64;
use std::fmt::Write as _;

/// Escapes `& < > " '` for text and attribute values.
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

const STYLE: &str = r#"
body{font-family:-apple-system,Helvetica,Arial,sans-serif;font-size:20px;margin:0;background:#f4f4f4;color:#161616}
header{background:#161616;color:#fff;padding:16px 24px}
header h1{margin:0;font-size:25px;font-weight:600}header p{margin:4px 0 0;color:#c6c6c6;font-size:16px}
main{padding:16px 24px;max-width:1200px;margin:0 auto}
section.doc{background:#fff;margin:16px 0;padding:16px 20px;border-left:4px solid #0f62fe}
h2{margin:0 0 8px;font-size:22.5px}h3{margin:16px 0 6px;font-size:19px}
table{border-collapse:collapse;font-size:15px;margin:6px 0;display:block;max-width:100%;overflow-x:auto}
th,td{border:1px solid #c6c6c6;padding:3px 8px;text-align:left;vertical-align:top}
th{background:#e0e0e0}td.n{text-align:right;font-variant-numeric:tabular-nums}
.note{font-size:15px;color:#525252}.err{color:#a2191f;font-weight:600}
.badge{display:inline-block;background:#d0e2ff;color:#001d6c;padding:1px 8px;border-radius:10px;font-size:14px}
.page{border-top:1px solid #e0e0e0;margin-top:16px;padding-top:8px}
.controls label{margin-right:14px;font-size:15px}.controls{margin:6px 0}
.stage{position:relative;display:block;max-width:100%;box-sizing:border-box;border:1px solid #8d8d8d;background:#fff;line-height:0}
.stage img,.stage svg{display:block}.stage img{max-width:100%;height:auto}.stage svg{position:absolute;left:0;top:0;width:100%;height:100%}
.words rect{fill:rgba(15,98,254,.12);stroke:#0f62fe;stroke-width:.4}
.lines rect{fill:none;stroke:#198038;stroke-width:.8}
.shapes rect{fill:none;stroke:#da1e28;stroke-width:.8}
.images rect{fill:rgba(255,131,43,.2);stroke:#ff832b;stroke-width:1}
.tables rect{fill:none;stroke:#8a3ffc;stroke-width:1.6}
.toggle-words:not(:checked)~.stage .words,.toggle-lines:not(:checked)~.stage .lines,
.toggle-shapes:not(:checked)~.stage .shapes,.toggle-images:not(:checked)~.stage .images,
.toggle-tables:not(:checked)~.stage .tables{display:none}
pre{background:#f4f4f4;padding:8px;overflow:auto;font-size:15px;max-height:240px}
"#;

fn rect(o: &mut String, b: &BBox) {
    let _ = write!(
        o,
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/>",
        number(b.x0),
        number(b.y0),
        number(b.width()),
        number(b.height())
    );
}

fn table_head(o: &mut String, heads: &[&str]) {
    o.push_str("<table><tr>");
    for h in heads {
        let _ = write!(o, "<th>{h}</th>");
    }
    o.push_str("</tr>");
}

/// A row of four right-aligned coordinates.
fn coords(o: &mut String, b: &BBox) {
    let _ = write!(
        o,
        "<td class=\"n\">{}</td><td class=\"n\">{}</td><td class=\"n\">{}</td><td class=\"n\">{}</td>",
        number(b.x0),
        number(b.y0),
        number(b.x1),
        number(b.y1)
    );
}

fn page_section(o: &mut String, doc: &DocData, di: usize, p: &PageData) {
    let _ = write!(o, "<div class=\"page\"><h3>Page {}</h3>", p.number);
    if !p.ok {
        let _ = write!(
            o,
            "<p class=\"err\">This page failed: {}</p></div>",
            escape(&p.error)
        );
        return;
    }
    let _ = write!(
        o,
        "<p class=\"note\">{} x {} pt, rotation {}, {} characters, {} words, {} lines, {} shapes, {} images, {} detected table(s)</p>",
        number(p.width),
        number(p.height),
        p.rotation,
        p.char_count,
        p.words.len(),
        p.lines.len(),
        p.shapes.len(),
        p.images.len(),
        p.structure.tables.len()
    );

    let id = format!("d{di}p{}", p.number);
    o.push_str("<div class=\"controls\">");
    for k in ["words", "lines", "shapes", "images", "tables"] {
        let _ = write!(
            o,
            "<input type=\"checkbox\" class=\"toggle-{k}\" id=\"{id}-{k}\""
        );
        if k == "words" || k == "tables" {
            o.push_str(" checked");
        }
        let _ = write!(o, "> <label for=\"{id}-{k}\">{k}</label>");
    }
    let _ = write!(
        o,
        "<div class=\"stage\" style=\"width:{}px\">",
        number(p.width)
    );
    if p.png.is_empty() {
        let _ = write!(
            o,
            "<div style=\"width:{}px;height:{}px\"></div>",
            number(p.width),
            number(p.height)
        );
    } else {
        let _ = write!(
            o,
            "<img alt=\"Render of page {} of {}\" src=\"data:image/png;base64,{}\" width=\"{}\" height=\"{}\">",
            p.number,
            escape(&doc.file),
            base64(&p.png),
            number(p.width),
            number(p.height)
        );
    }
    // The SVG uses PDF points with the y axis flipped, so boxes can be drawn with their PDF coordinates.
    let _ = write!(
        o,
        "<svg viewBox=\"0 0 {} {}\" xmlns=\"http://www.w3.org/2000/svg\"><g transform=\"translate(0,{}) scale(1,-1)\">",
        number(p.width),
        number(p.height),
        number(p.height)
    );
    o.push_str("<g class=\"words\">");
    for c in &p.words {
        rect(o, &c.bbox);
    }
    o.push_str("</g><g class=\"lines\">");
    for c in &p.lines {
        rect(o, &c.bbox);
    }
    o.push_str("</g><g class=\"shapes\">");
    for s in &p.shapes {
        rect(o, &s.bbox);
    }
    o.push_str("</g><g class=\"images\">");
    for im in &p.images {
        rect(o, &im.bbox);
    }
    o.push_str("</g><g class=\"tables\">");
    for t in &p.structure.tables {
        rect(o, &t.bbox);
    }
    o.push_str("</g></g></svg></div></div>");

    let _ = write!(o, "<h3>Text</h3><pre>{}</pre>", escape(&p.text));

    if !p.structure.tables.is_empty() {
        o.push_str(
            "<h3>Detected tables <span class=\"badge\">demo post-processing</span></h3>\
             <p class=\"note\">Found from stroked shape lines and word cells by this demo, not by docling-pdf.</p>",
        );
        for t in &p.structure.tables {
            o.push_str("<table>");
            for row in &t.cells {
                o.push_str("<tr>");
                for cell in row {
                    let _ = write!(o, "<td>{}</td>", escape(cell));
                }
                o.push_str("</tr>");
            }
            o.push_str("</table>");
        }
    }
    if !p.structure.blocks.is_empty() {
        o.push_str("<h3>Reading order <span class=\"badge\">demo post-processing</span></h3><ol>");
        for b in &p.structure.blocks {
            let _ = write!(o, "<li><pre>{}</pre></li>", escape(&b.text()));
        }
        o.push_str("</ol>");
    }

    if !p.shapes.is_empty() {
        o.push_str("<h3>Shapes</h3>");
        table_head(o, &["#", "x0", "y0", "x1", "y1", "line width"]);
        for (i, s) in p.shapes.iter().enumerate() {
            let _ = write!(o, "<tr><td class=\"n\">{}</td>", i + 1);
            coords(o, &s.bbox);
            let _ = write!(o, "<td class=\"n\">{}</td></tr>", number(s.line_width));
        }
        o.push_str("</table>");
    }
    if !p.images.is_empty() {
        o.push_str("<h3>Images</h3>");
        table_head(o, &["#", "x0", "y0", "x1", "y1", "pixels", "visible"]);
        for (i, im) in p.images.iter().enumerate() {
            let _ = write!(o, "<tr><td class=\"n\">{}</td>", i + 1);
            coords(o, &im.bbox);
            let _ = write!(
                o,
                "<td>{} x {}</td><td>{}</td></tr>",
                im.width,
                im.height,
                if im.visible { "yes" } else { "no" }
            );
        }
        o.push_str("</table>");
    }
    o.push_str("<h3>Words</h3>");
    table_head(o, &["text", "x0", "y0", "x1", "y1"]);
    for c in &p.words {
        let _ = write!(o, "<tr><td>{}</td>", escape(&c.text));
        coords(o, &c.bbox);
        o.push_str("</tr>");
    }
    o.push_str("</table>");
    if !p.timings.is_empty() {
        o.push_str("<h3>Timings</h3>");
        table_head(o, &["step", "seconds"]);
        for t in &p.timings {
            let _ = write!(
                o,
                "<tr><td>{}</td><td class=\"n\">{}</td></tr>",
                escape(&t.step),
                number(t.seconds)
            );
        }
        o.push_str("</table>");
    }
    o.push_str("</div>");
}

/// The complete report for one or more documents. `generated` is a timestamp text shown in the header and
/// `implementation` names the program that wrote it ("C++ demo" or "Rust demo").
pub fn report(docs: &[DocData], generated: &str, implementation: &str) -> String {
    let mut o = String::new();
    let _ = write!(
        o,
        "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
         <title>docling-pdf demo report</title><style>{STYLE}</style></head><body>\
         <header><h1>docling-pdf demo report</h1><p>{}, generated {}. {} document(s).</p></header><main>",
        escape(implementation),
        escape(generated),
        docs.len()
    );
    for (di, d) in docs.iter().enumerate() {
        let _ = write!(o, "<section class=\"doc\"><h2>{}</h2>", escape(&d.file));
        if !d.error.is_empty() {
            let _ = write!(
                o,
                "<p class=\"err\">Could not load this document: {}</p></section>",
                escape(&d.error)
            );
            continue;
        }
        let _ = write!(
            o,
            "<p class=\"note\">docling-pdf {}, PDF {}, {} page(s)</p>",
            escape(&d.library_version),
            escape(&d.pdf_version),
            d.page_count
        );
        if !d.info.is_empty() {
            table_head(&mut o, &["key", "value"]);
            for (k, v) in &d.info {
                let _ = write!(o, "<tr><td>{}</td><td>{}</td></tr>", escape(k), escape(v));
            }
            o.push_str("</table>");
        }
        for p in &d.pages {
            page_section(&mut o, d, di, p);
        }
        o.push_str("</section>");
    }
    o.push_str("</main></body></html>\n");
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Cell, Table};

    fn word(t: &str) -> Cell {
        Cell::new(t, BBox::new(1.0, 2.0, 3.0, 4.0))
    }

    #[test]
    fn escape_handles_the_five_special_characters() {
        assert_eq!(
            escape("<script>alert('x') & \"y\"</script>"),
            "&lt;script&gt;alert(&#39;x&#39;) &amp; &quot;y&quot;&lt;/script&gt;"
        );
    }

    #[test]
    fn report_escapes_hostile_pdf_text_and_has_no_scripts_or_external_requests() {
        let page = PageData {
            number: 1,
            width: 100.0,
            height: 100.0,
            text: "<img src=x onerror=alert(1)>".into(),
            words: vec![word("<b>bold</b>")],
            png: vec![1, 2, 3],
            ..PageData::default()
        };
        let d = DocData {
            file: "<evil>.pdf".into(),
            library_version: "0.1.0".into(),
            pdf_version: "1.4".into(),
            page_count: 1,
            info: vec![("Title".into(), "<script>alert(1)</script>".into())],
            pages: vec![page],
            ..DocData::default()
        };
        let out = report(&[d], "20260101_000000", "Rust demo");
        assert!(!out.contains("<script"));
        assert!(!out.contains("<evil>"));
        assert!(out.contains("&lt;evil&gt;.pdf"));
        assert!(!out.contains("<img src=x"));
        assert!(out.contains("&lt;b&gt;bold&lt;/b&gt;"));
        // the only URL is the SVG namespace
        assert_eq!(
            out.matches("http://").count(),
            out.matches("http://www.w3.org/2000/svg").count()
        );
        assert!(!out.contains("https://"));
        assert!(out.contains("data:image/png;base64,AQID"));
        assert!(out.contains("Rust demo, generated 20260101_000000"));
    }

    #[test]
    fn failed_pages_and_documents_are_reported() {
        let bad = DocData {
            file: "bad.pdf".into(),
            error: "damaged file".into(),
            ..DocData::default()
        };
        let ok = DocData {
            file: "ok.pdf".into(),
            page_count: 1,
            pages: vec![PageData {
                number: 1,
                ok: false,
                error: "page broke".into(),
                ..PageData::default()
            }],
            ..DocData::default()
        };
        let out = report(&[bad, ok], "t", "Rust demo");
        assert!(out.contains("damaged file"));
        assert!(out.contains("page broke"));
    }

    #[test]
    fn detected_tables_are_labelled_as_demo_post_processing() {
        let mut page = PageData {
            number: 1,
            width: 10.0,
            height: 10.0,
            ..PageData::default()
        };
        page.structure.tables.push(Table {
            bbox: BBox::default(),
            rows: 1,
            cols: 1,
            cells: vec![vec!["cell".into()]],
        });
        let d = DocData {
            file: "t.pdf".into(),
            pages: vec![page],
            ..DocData::default()
        };
        let out = report(&[d], "t", "Rust demo");
        assert!(out.contains("demo post-processing"));
        assert!(out.contains("<td>cell</td>"));
    }
}
