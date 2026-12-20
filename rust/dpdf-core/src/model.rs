//! Plain data model shared by every part of the demo. It holds no docling-pdf types, so the writers, the
//! post-processing and the HTML report can be unit tested without the library or a PDF.

/// A box in PDF points: `(x0, y0)` is the bottom-left corner, `(x1, y1)` the top-right corner (y grows
/// upwards).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BBox {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl BBox {
    pub fn new(x0: f64, y0: f64, x1: f64, y1: f64) -> BBox {
        BBox { x0, y0, x1, y1 }
    }
    pub fn width(&self) -> f64 {
        self.x1 - self.x0
    }
    pub fn height(&self) -> f64 {
        self.y1 - self.y0
    }
    pub fn cx(&self) -> f64 {
        (self.x0 + self.x1) / 2.0
    }
    pub fn cy(&self) -> f64 {
        (self.y0 + self.y1) / 2.0
    }
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x0 && x <= self.x1 && y >= self.y0 && y <= self.y1
    }
}

/// A word or a text line cell.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cell {
    pub text: String,
    pub bbox: BBox,
}

impl Cell {
    pub fn new(text: &str, bbox: BBox) -> Cell {
        Cell {
            text: text.to_string(),
            bbox,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shape {
    pub bbox: BBox,
    pub line_width: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImageItem {
    pub bbox: BBox,
    pub width: i32,
    pub height: i32,
    pub visible: bool,
}

impl Default for ImageItem {
    fn default() -> Self {
        ImageItem {
            bbox: BBox::default(),
            width: 0,
            height: 0,
            visible: true,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Timing {
    pub step: String,
    pub seconds: f64,
}

/// A group of text lines that belong together (demo post-processing).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Block {
    pub bbox: BBox,
    pub lines: Vec<String>,
}

impl Block {
    /// The lines joined by `\n`.
    pub fn text(&self) -> String {
        self.lines.join("\n")
    }
}

/// A ruled table found from stroked lines (demo post-processing).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    pub bbox: BBox,
    pub rows: usize,
    pub cols: usize,
    /// `cells[row][col]`, rows from the top.
    pub cells: Vec<Vec<String>>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Structure {
    /// In reading order.
    pub blocks: Vec<Block>,
    pub tables: Vec<Table>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PageData {
    pub number: i32,
    pub ok: bool,
    /// Set when `!ok`.
    pub error: String,
    pub width: f64,
    pub height: f64,
    pub rotation: i32,
    pub char_count: usize,
    pub text: String,
    pub words: Vec<Cell>,
    pub lines: Vec<Cell>,
    pub shapes: Vec<Shape>,
    pub images: Vec<ImageItem>,
    /// Stroked axis-aligned segments (`Page::shape_lines`).
    pub horizontal_lines: Vec<BBox>,
    pub vertical_lines: Vec<BBox>,
    pub timings: Vec<Timing>,
    pub structure: Structure,
    /// The rendered page, empty when not rendered.
    pub png: Vec<u8>,
}

impl Default for PageData {
    fn default() -> Self {
        PageData {
            number: 0,
            ok: true,
            error: String::new(),
            width: 0.0,
            height: 0.0,
            rotation: 0,
            char_count: 0,
            text: String::new(),
            words: Vec::new(),
            lines: Vec::new(),
            shapes: Vec::new(),
            images: Vec::new(),
            horizontal_lines: Vec::new(),
            vertical_lines: Vec::new(),
            timings: Vec::new(),
            structure: Structure::default(),
            png: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DocData {
    /// File name only.
    pub file: String,
    pub library_version: String,
    pub pdf_version: String,
    pub page_count: i32,
    /// Set when the document could not be loaded.
    pub error: String,
    /// The `/Info` dictionary, sorted by key.
    pub info: Vec<(String, String)>,
    /// Sorted by page number.
    pub pages: Vec<PageData>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bbox_geometry() {
        let b = BBox::new(10.0, 20.0, 30.0, 60.0);
        assert_eq!(b.width(), 20.0);
        assert_eq!(b.height(), 40.0);
        assert_eq!(b.cx(), 20.0);
        assert_eq!(b.cy(), 40.0);
        assert!(b.contains(10.0, 20.0));
        assert!(b.contains(30.0, 60.0));
        assert!(!b.contains(9.9, 40.0));
    }

    #[test]
    fn block_text_joins_lines() {
        let b = Block {
            bbox: BBox::default(),
            lines: vec!["a".into(), "b".into()],
        };
        assert_eq!(b.text(), "a\nb");
        assert_eq!(Block::default().text(), "");
    }

    #[test]
    fn defaults_are_ok_and_visible() {
        assert!(PageData::default().ok);
        assert!(ImageItem::default().visible);
    }
}
