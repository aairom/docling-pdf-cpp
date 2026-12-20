//! Fixture PDFs and the edit demo, built with `PdfEditor` (text, metadata, outline, link, rotation) and the
//! raw PDF writer of `dpdf-core` (the ruled table: `PdfEditor` cannot draw lines).

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use docling_pdf::{EditorOptions, OutlineItem, PdfEditor, Rect, Source, StandardFont};
use dpdf_core::fixture::{self, PAGE_HEIGHT, PAGE_WIDTH};
use dpdf_core::util::write_file;

use crate::error::{Error, Result};
use crate::extract::{extract_document, ExtractOptions};

const BLACK: [f64; 3] = [0.0, 0.0, 0.0];

fn new_editor() -> Result<PdfEditor> {
    Ok(PdfEditor::new(EditorOptions::default())?)
}

fn text_document(path: &Path) -> Result<()> {
    let editor = new_editor()?;
    for (i, tp) in fixture::TEXT_PAGES.iter().enumerate() {
        let no = i32::try_from(i + 1).unwrap_or(i32::MAX);
        editor.insert_blank_page(no, PAGE_WIDTH, PAGE_HEIGHT)?;
        editor.draw_text(
            no,
            tp.title,
            72.0,
            720.0,
            20.0,
            StandardFont::HelveticaBold,
            BLACK,
        )?;
        let mut y = 680.0;
        for line in tp.lines {
            editor.draw_text(no, line, 72.0, y, 12.0, StandardFont::Helvetica, BLACK)?;
            y -= 20.0;
        }
    }
    let meta: Vec<(&str, Option<&str>)> = fixture::METADATA
        .iter()
        .map(|(k, v)| (*k, Some(*v)))
        .collect();
    editor.add_metadata(&meta)?;
    for (i, tp) in fixture::TEXT_PAGES.iter().enumerate() {
        let item = OutlineItem {
            title: tp.title.to_string(),
            page_no: Some(i32::try_from(i + 1).unwrap_or(i32::MAX)),
            ..OutlineItem::default()
        };
        editor.add_outline_item(&item, None)?;
    }
    editor.add_link(
        1,
        Rect {
            x0: 72.0,
            y0: 660.0,
            x1: 300.0,
            y1: 680.0,
        },
        2,
    )?;
    editor.write_to_path(path)?;
    Ok(())
}

fn edited_document(path: &Path) -> Result<()> {
    let editor = new_editor()?;
    for i in 1..=2 {
        editor.insert_blank_page(i, PAGE_WIDTH, PAGE_HEIGHT)?;
        let text = if i == 1 {
            "Edited document: page 1"
        } else {
            "Edited document: page 2 (rotated)"
        };
        editor.draw_text(i, text, 72.0, 700.0, 16.0, StandardFont::Helvetica, BLACK)?;
    }
    editor.rotate_page(2, 90)?;
    editor.add_metadata(&[
        ("Title", Some("Edited fixture")),
        ("Producer", Some("dpdf-demo")),
    ])?;
    editor.write_to_path(path)?;
    Ok(())
}

/// Writes the three fixtures into `dir`, with the file names prefixed by `ts_`: `text_document.pdf`,
/// `ruled_table.pdf` and `edited_document.pdf`. Returns the paths in that order.
pub fn generate_fixtures(dir: &Path, ts: &str) -> Result<Vec<PathBuf>> {
    std::fs::create_dir_all(dir)?;
    let text = dir.join(format!("{ts}_text_document.pdf"));
    text_document(&text)?;
    let table = dir.join(format!("{ts}_ruled_table.pdf"));
    write_file(&table, fixture::ruled_table_pdf()?)?;
    let edited = dir.join(format!("{ts}_edited_document.pdf"));
    edited_document(&edited)?;
    Ok(vec![text, table, edited])
}

/// Opens `source`, rotates page 1 by 90 degrees, stamps text on it, sets the producer and writes `out`; then
/// parses `out` again and returns a summary that proves the changes.
pub fn edit_document(source: &Path, out: &Path) -> Result<String> {
    {
        let editor = PdfEditor::open(&Source::from_file(source, None)?, EditorOptions::default())?;
        editor.rotate_page(1, 90)?;
        editor.draw_text(
            1,
            "Edited by dpdf-demo",
            72.0,
            40.0,
            12.0,
            StandardFont::Helvetica,
            BLACK,
        )?;
        editor.add_metadata(&[("Producer", Some("dpdf-demo edit"))])?;
        editor.write_to_path(out)?;
    }
    // Prove the edits by parsing the result again.
    let options = ExtractOptions {
        render: false,
        ..ExtractOptions::default()
    };
    let doc = extract_document(out, &options);
    if !doc.error.is_empty() {
        return Err(Error::message(format!(
            "edited file cannot be read: {}",
            doc.error
        )));
    }
    let first = doc
        .pages
        .first()
        .ok_or_else(|| Error::message("edited file has no page"))?;
    let producer = doc
        .info
        .iter()
        .find(|(k, _)| k == "Producer")
        .map_or("", |(_, v)| v.as_str());
    let mut s = String::new();
    let _ = writeln!(s, "pages: {}", doc.page_count);
    let _ = writeln!(s, "page 1 rotation: {}", first.rotation);
    let stamp = if first.text.contains("Edited by dpdf-demo") {
        "yes"
    } else {
        "no"
    };
    let _ = writeln!(s, "stamp found: {stamp}");
    let _ = writeln!(s, "producer: {producer}");
    Ok(s)
}
