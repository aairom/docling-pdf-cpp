//! Extraction: docling-pdf pages into the plain data model of `dpdf-core`.
//!
//! A document that cannot be loaded gives `DocData::error`, never a panic or an `Err`; a page that fails gives
//! `PageData::ok == false`. One parser serves all documents, so their pages share the worker threads.

use std::collections::HashMap;
use std::path::Path;

use docling_pdf::{
    CellKind, Column, DocumentId, Page, PageRequest, Parser, ParserOptions, ShapeLineOptions,
    Source, TextMode,
};
use dpdf_core::model::{BBox, Cell, DocData, ImageItem, PageData, Shape, Timing};
use dpdf_core::{png, structure};

use crate::error::Result;

/// What to extract and how.
#[derive(Clone, Debug)]
pub struct ExtractOptions {
    /// Render each page at `scale` and keep the PNG.
    pub render: bool,
    /// Multiples of 72 ppi.
    pub scale: f64,
    /// Keep the library's timings (they differ on every run).
    pub timings: bool,
    pub threads: i32,
}

impl Default for ExtractOptions {
    fn default() -> Self {
        ExtractOptions {
            render: true,
            scale: 1.0,
            timings: false,
            threads: 4,
        }
    }
}

/// Tolerance of `shape_lines`, in points.
const SHAPE_LINE_TOLERANCE: f64 = 0.5;

fn at(column: &Column<f64>, i: usize) -> f64 {
    column.get(i).unwrap_or(0.0)
}

fn read_cells(page: &Page, kind: CellKind) -> Result<Vec<Cell>> {
    let table = page.cells(kind)?;
    let n = table.len();
    let mut out = Vec::with_capacity(n);
    if n == 0 {
        return Ok(out);
    }
    // Keep every column alive while its text rows are used.
    let text = table.text()?;
    let (x0, y0, x1, y1) = (table.x0()?, table.y0()?, table.x1()?, table.y1()?);
    for i in 0..n {
        out.push(Cell {
            text: text.get(i)?.to_string(),
            bbox: BBox::new(at(&x0, i), at(&y0, i), at(&x1, i), at(&y1, i)),
        });
    }
    Ok(out)
}

fn read_boxes(table: &docling_pdf::BoxTable) -> Result<Vec<BBox>> {
    let n = table.len();
    let mut out = Vec::with_capacity(n);
    if n == 0 {
        return Ok(out);
    }
    let (x0, y0, x1, y1) = (table.x0()?, table.y0()?, table.x1()?, table.y1()?);
    for i in 0..n {
        out.push(BBox::new(at(&x0, i), at(&y0, i), at(&x1, i), at(&y1, i)));
    }
    Ok(out)
}

fn read_page(page: &Page, options: &ExtractOptions) -> Result<PageData> {
    let mut p = PageData {
        number: page.number(),
        ..PageData::default()
    };
    let g = page.geometry();
    p.width = g.width;
    p.height = g.height;
    p.rotation = g.rotation;
    p.char_count = page.cells(CellKind::CharCells)?.len();
    p.text = page.text(TextMode::Plain)?;
    p.words = read_cells(page, CellKind::WordCells)?;
    p.lines = read_cells(page, CellKind::LineCells)?;

    let shapes = page.shapes()?;
    if !shapes.is_empty() {
        let (x0, y0, x1, y1) = (shapes.x0()?, shapes.y0()?, shapes.x1()?, shapes.y1()?);
        let lw = shapes.line_width()?;
        for i in 0..shapes.len() {
            p.shapes.push(Shape {
                bbox: BBox::new(at(&x0, i), at(&y0, i), at(&x1, i), at(&y1, i)),
                line_width: at(&lw, i),
            });
        }
    }

    let images = page.images()?;
    if !images.is_empty() {
        let (x0, y0, x1, y1) = (images.x0()?, images.y0()?, images.x1()?, images.y1()?);
        let (w, h) = (images.image_width()?, images.image_height()?);
        let visible = images.is_visible()?;
        for i in 0..images.len() {
            p.images.push(ImageItem {
                bbox: BBox::new(at(&x0, i), at(&y0, i), at(&x1, i), at(&y1, i)),
                width: w.get(i).unwrap_or(0),
                height: h.get(i).unwrap_or(0),
                visible: visible.get(i).unwrap_or(0) != 0,
            });
        }
    }

    // Stroked axis-aligned segments: the input of the ruled-table detection.
    p.horizontal_lines = read_boxes(&page.shape_lines(ShapeLineOptions {
        horizontal: true,
        vertical: false,
        tolerance: SHAPE_LINE_TOLERANCE,
    })?)?;
    p.vertical_lines = read_boxes(&page.shape_lines(ShapeLineOptions {
        horizontal: false,
        vertical: true,
        tolerance: SHAPE_LINE_TOLERANCE,
    })?)?;

    if options.timings {
        let timings = page.timings()?;
        if !timings.is_empty() {
            let step = timings.step()?;
            let seconds = timings.seconds()?;
            for i in 0..timings.len() {
                p.timings.push(Timing {
                    step: step.get(i)?.to_string(),
                    seconds: at(&seconds, i),
                });
            }
        }
    }

    p.structure = structure::analyze(&p.lines, &p.words, &p.horizontal_lines, &p.vertical_lines);

    if options.render {
        // A page that cannot be rendered is still reported, without a picture.
        p.png = render_png(page, options.scale).unwrap_or_default();
    }
    Ok(p)
}

fn render_png(page: &Page, scale: f64) -> Result<Vec<u8>> {
    let image = page.render(scale)?;
    let bytes = png::encode_rgb(
        usize::try_from(image.width()).unwrap_or(0),
        usize::try_from(image.height()).unwrap_or(0),
        image.pixels(),
        usize::try_from(image.stride()).unwrap_or(0),
    )?;
    Ok(bytes)
}

fn read_document_info(parser: &Parser, id: DocumentId, doc: &mut DocData) -> Result<()> {
    let info = parser.document_info(id)?;
    doc.pdf_version = info.pdf_version();
    let table = info.info()?;
    if !table.is_empty() {
        let (key, value) = (table.key()?, table.value()?);
        for i in 0..table.len() {
            doc.info
                .push((key.get(i)?.to_string(), value.get(i)?.to_string()));
        }
    }
    doc.info.sort();
    Ok(())
}

fn blank_page(error: String) -> PageData {
    PageData {
        ok: false,
        error,
        ..PageData::default()
    }
}

/// Parses several PDFs with one parser.
pub fn extract_documents<P: AsRef<Path>>(pdfs: &[P], options: &ExtractOptions) -> Vec<DocData> {
    let mut docs: Vec<DocData> = pdfs
        .iter()
        .map(|p| DocData {
            file: p
                .as_ref()
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            library_version: docling_pdf::version().to_string(),
            ..DocData::default()
        })
        .collect();

    let parser = match Parser::new(ParserOptions {
        threads: options.threads.max(1),
        max_pending_results: 32,
        release_native_memory_every_n_pages: 0,
    }) {
        Ok(p) => p,
        Err(e) => {
            for d in &mut docs {
                d.error = e.to_string();
            }
            return docs;
        }
    };

    let mut by_id: HashMap<u64, usize> = HashMap::new();
    let mut requests = Vec::new();
    for (i, pdf) in pdfs.iter().enumerate() {
        let loaded = (|| -> Result<DocumentId> {
            let id = parser.load(&Source::from_file(pdf.as_ref(), None)?)?;
            docs[i].page_count = parser.page_count(id)?;
            read_document_info(&parser, id, &mut docs[i])?;
            Ok(id)
        })();
        match loaded {
            Ok(id) => {
                by_id.insert(id.0, i);
                requests.push(PageRequest::all(id).renderable(options.render));
            }
            Err(e) => docs[i].error = e.to_string(),
        }
    }
    if requests.is_empty() {
        return docs;
    }

    match parser.run(&requests) {
        Ok(run) => {
            for next in run {
                let result = match next {
                    Ok(r) => r,
                    Err(e) => {
                        // The run failed outside a page; it is over.
                        for &i in by_id.values() {
                            if docs[i].error.is_empty() {
                                docs[i].error = e.to_string();
                            }
                        }
                        break;
                    }
                };
                let Some(&i) = by_id.get(&result.document().0) else {
                    continue;
                };
                let mut page = match result.page() {
                    Ok(page) => {
                        read_page(page, options).unwrap_or_else(|e| blank_page(e.to_string()))
                    }
                    Err(e) => blank_page(e.to_string()),
                };
                page.number = result.page_number();
                docs[i].pages.push(page);
            }
        }
        Err(e) => {
            for &i in by_id.values() {
                docs[i].error = e.to_string();
            }
        }
    }
    for d in &mut docs {
        d.pages.sort_by_key(|p| p.number);
    }
    docs
}

/// Parses one PDF.
pub fn extract_document(pdf: &Path, options: &ExtractOptions) -> DocData {
    extract_documents(&[pdf], options).pop().unwrap_or_default()
}
