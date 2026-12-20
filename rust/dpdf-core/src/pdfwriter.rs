//! A tiny, deterministic PDF writer for the ruled-table fixture. `PdfEditor` has no line drawing call, and the
//! demo needs stroked lines, so this writer produces pages with built-in Helvetica text and stroked segments.
//! It writes the same bytes as the C++ twin.

use std::fmt;

/// Misuse of the builder.
#[derive(Debug, PartialEq, Eq)]
pub enum PdfWriterError {
    NoPages,
    InvalidPageSize,
    PageOutOfRange(usize),
}

impl fmt::Display for PdfWriterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PdfWriterError::NoPages => f.write_str("a PDF needs at least one page"),
            PdfWriterError::InvalidPageSize => f.write_str("page size must be positive"),
            PdfWriterError::PageOutOfRange(i) => write!(f, "page index {i} is out of range"),
        }
    }
}

impl std::error::Error for PdfWriterError {}

/// Escapes a string for a PDF literal string: backslash and parentheses.
pub fn escape_literal(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(c, '\\' | '(' | ')') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Fixed 2-decimal numbers keep the output identical in every locale and in the C++ twin.
pub fn fmt_num(v: f64) -> String {
    let s = format!("{v:.2}");
    if s == "-0.00" {
        "0.00".to_string()
    } else {
        s
    }
}

struct Page {
    width: f64,
    height: f64,
    content: String,
}

/// Builds a PDF with Helvetica text and stroked line segments.
#[derive(Default)]
pub struct Builder {
    pages: Vec<Page>,
}

impl Builder {
    pub fn new() -> Builder {
        Builder::default()
    }

    /// Starts a page of the given size in points and returns its index.
    pub fn add_page(&mut self, width: f64, height: f64) -> Result<usize, PdfWriterError> {
        if width.is_nan() || height.is_nan() || width <= 0.0 || height <= 0.0 {
            return Err(PdfWriterError::InvalidPageSize);
        }
        self.pages.push(Page {
            width,
            height,
            content: String::new(),
        });
        Ok(self.pages.len() - 1)
    }

    fn page_mut(&mut self, page: usize) -> Result<&mut Page, PdfWriterError> {
        self.pages
            .get_mut(page)
            .ok_or(PdfWriterError::PageOutOfRange(page))
    }

    /// Helvetica text with its baseline start at `(x, y)`.
    pub fn text(
        &mut self,
        page: usize,
        s: &str,
        x: f64,
        y: f64,
        size: f64,
    ) -> Result<(), PdfWriterError> {
        let op = format!(
            "BT /F1 {} Tf {} {} Td ({}) Tj ET\n",
            fmt_num(size),
            fmt_num(x),
            fmt_num(y),
            escape_literal(s)
        );
        self.page_mut(page)?.content.push_str(&op);
        Ok(())
    }

    /// A stroked line segment.
    pub fn line(
        &mut self,
        page: usize,
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        width: f64,
    ) -> Result<(), PdfWriterError> {
        let op = format!(
            "{} w {} {} m {} {} l S\n",
            fmt_num(width),
            fmt_num(x0),
            fmt_num(y0),
            fmt_num(x1),
            fmt_num(y1)
        );
        self.page_mut(page)?.content.push_str(&op);
        Ok(())
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    /// The whole file: header, objects, cross-reference table and trailer.
    pub fn build(&self) -> Result<String, PdfWriterError> {
        if self.pages.is_empty() {
            return Err(PdfWriterError::NoPages);
        }
        // Object numbers: 1 catalog, 2 page tree, 3 font, then (page, content) pairs.
        let mut objects: Vec<String> = vec!["<< /Type /Catalog /Pages 2 0 R >>".to_string()];
        let kids: String = (0..self.pages.len())
            .map(|i| format!("{} 0 R ", 4 + 2 * i))
            .collect();
        objects.push(format!(
            "<< /Type /Pages /Kids [{kids}] /Count {} >>",
            self.pages.len()
        ));
        objects.push(
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
                .to_string(),
        );
        for (i, p) in self.pages.iter().enumerate() {
            objects.push(format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>",
                fmt_num(p.width),
                fmt_num(p.height),
                5 + 2 * i
            ));
            objects.push(format!(
                "<< /Length {} >>\nstream\n{}endstream",
                p.content.len(),
                p.content
            ));
        }

        let mut out = String::from("%PDF-1.4\n");
        let mut offsets = Vec::with_capacity(objects.len());
        for (i, obj) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.push_str(&format!("{} 0 obj\n{obj}\nendobj\n", i + 1));
        }
        let xref = out.len();
        out.push_str(&format!(
            "xref\n0 {}\n0000000000 65535 f \n",
            objects.len() + 1
        ));
        for off in offsets {
            out.push_str(&format!("{off:010} 00000 n \n"));
        }
        out.push_str(&format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        ));
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_literal_protects_parentheses_and_backslashes() {
        assert_eq!(escape_literal("a(b)c\\d"), "a\\(b\\)c\\\\d");
    }

    #[test]
    fn fmt_num_uses_a_dot_and_two_decimals() {
        assert_eq!(fmt_num(1.0), "1.00");
        assert_eq!(fmt_num(-0.001), "0.00");
        assert_eq!(fmt_num(12.5), "12.50");
        assert_eq!(fmt_num(0.125), "0.12"); // round half to even on the binary value, as printf does
    }

    #[test]
    fn file_has_header_trailer_and_correct_xref_offsets() {
        let mut b = Builder::new();
        let page = b.add_page(200.0, 100.0).unwrap();
        b.text(page, "Hello (world)", 10.0, 10.0, 12.0).unwrap();
        b.line(page, 0.0, 0.0, 100.0, 0.0, 1.0).unwrap();
        let pdf = b.build().unwrap();
        assert!(pdf.starts_with("%PDF-1.4"));
        assert!(pdf.contains("%%EOF"));

        let sx = pdf.rfind("startxref\n").unwrap();
        let xref_off: usize = pdf[sx + 10..].lines().next().unwrap().parse().unwrap();
        assert_eq!(&pdf[xref_off..xref_off + 4], "xref");

        let mut lines = pdf[xref_off..].lines();
        lines.next(); // "xref"
        let count: usize = lines
            .next()
            .unwrap()
            .split(' ')
            .nth(1)
            .unwrap()
            .parse()
            .unwrap();
        lines.next(); // the free entry
        for n in 1..count {
            let off: usize = lines.next().unwrap()[..10].parse().unwrap();
            assert!(pdf[off..].starts_with(&format!("{n} 0 obj")));
        }
        assert!(pdf.contains("Hello \\(world\\)"));
    }

    #[test]
    fn stream_length_matches_the_content() {
        let mut b = Builder::new();
        let page = b.add_page(100.0, 100.0).unwrap();
        b.text(page, "abc", 1.0, 2.0, 3.0).unwrap();
        let pdf = b.build().unwrap();
        let len_pos = pdf.find("/Length ").unwrap();
        let len: usize = pdf[len_pos + 8..]
            .split(' ')
            .next()
            .unwrap()
            .parse()
            .unwrap();
        let s = pdf.find("stream\n").unwrap() + 7;
        let e = pdf.find("endstream").unwrap();
        assert_eq!(e - s, len);
    }

    #[test]
    fn invalid_use_is_an_error() {
        let mut b = Builder::new();
        assert_eq!(b.build(), Err(PdfWriterError::NoPages));
        assert_eq!(b.add_page(0.0, 10.0), Err(PdfWriterError::InvalidPageSize));
        assert_eq!(
            b.add_page(f64::NAN, 10.0),
            Err(PdfWriterError::InvalidPageSize)
        );
        assert_eq!(
            b.text(0, "x", 0.0, 0.0, 1.0),
            Err(PdfWriterError::PageOutOfRange(0))
        );
        assert_eq!(b.page_count(), 0);
    }
}
