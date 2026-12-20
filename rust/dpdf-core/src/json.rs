//! A small JSON writer: compact output, escaped strings, doubles rounded to 3 decimals so that the C++ and
//! the Rust demo write the same text for the same number.

use std::fmt::Write as _;

/// Escapes a string for a JSON string literal (without the quotes).
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

/// A number with at most 3 decimals and no trailing zeros; NaN and infinity become 0.
pub fn number(v: f64) -> String {
    if !v.is_finite() {
        return "0".to_string();
    }
    let mut s = format!("{v:.3}");
    if s.contains('.') {
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
    if s == "-0" {
        s = "0".to_string();
    }
    s
}

/// Builds compact JSON text. Methods chain; a value right after a key needs no comma.
#[derive(Debug, Default)]
pub struct Writer {
    out: String,
    first: Vec<bool>,
    after_key: bool,
}

impl Writer {
    pub fn new() -> Writer {
        Writer::default()
    }

    pub fn begin_object(&mut self) -> &mut Self {
        self.open('{')
    }
    pub fn end_object(&mut self) -> &mut Self {
        self.close('}')
    }
    pub fn begin_array(&mut self) -> &mut Self {
        self.open('[')
    }
    pub fn end_array(&mut self) -> &mut Self {
        self.close(']')
    }

    pub fn key(&mut self, k: &str) -> &mut Self {
        self.separate();
        self.out.push('"');
        self.out.push_str(&escape(k));
        self.out.push_str("\":");
        self.after_key = true;
        self
    }

    pub fn value_str(&mut self, v: &str) -> &mut Self {
        self.separate();
        self.out.push('"');
        self.out.push_str(&escape(v));
        self.out.push('"');
        self
    }

    pub fn value_bool(&mut self, v: bool) -> &mut Self {
        self.separate();
        self.out.push_str(if v { "true" } else { "false" });
        self
    }

    pub fn value_f64(&mut self, v: f64) -> &mut Self {
        self.separate();
        self.out.push_str(&number(v));
        self
    }

    pub fn value_int(&mut self, v: i64) -> &mut Self {
        self.separate();
        let _ = write!(self.out, "{v}");
        self
    }

    /// `[x0, y0, x1, y1]`
    pub fn bbox(&mut self, x0: f64, y0: f64, x1: f64, y1: f64) -> &mut Self {
        self.begin_array();
        self.value_f64(x0).value_f64(y0).value_f64(x1).value_f64(y1);
        self.end_array()
    }

    pub fn as_str(&self) -> &str {
        &self.out
    }

    pub fn into_string(self) -> String {
        self.out
    }

    fn open(&mut self, c: char) -> &mut Self {
        self.separate();
        self.out.push(c);
        self.first.push(true);
        self
    }

    fn close(&mut self, c: char) -> &mut Self {
        self.out.push(c);
        self.first.pop();
        self
    }

    /// Writes the comma between siblings; a value right after a key needs none.
    fn separate(&mut self) {
        if self.after_key {
            self.after_key = false;
            return;
        }
        if let Some(first) = self.first.last_mut() {
            if !*first {
                self.out.push(',');
            }
            *first = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_handles_quotes_backslash_control_and_utf8() {
        assert_eq!(escape("a\"b\\c"), "a\\\"b\\\\c");
        assert_eq!(escape("line\nbreak\ttab"), "line\\nbreak\\ttab");
        assert_eq!(escape("\u{1}"), "\\u0001");
        assert_eq!(escape("caf\u{e9}"), "caf\u{e9}");
    }

    #[test]
    fn number_rounds_to_three_decimals_and_trims_zeros() {
        assert_eq!(number(1.0), "1");
        assert_eq!(number(1.5), "1.5");
        assert_eq!(number(2.0004), "2");
        assert_eq!(number(2.0006), "2.001");
        assert_eq!(number(-0.0001), "0");
        assert_eq!(number(-3.25), "-3.25");
        assert_eq!(number(100.0), "100");
    }

    #[test]
    fn non_finite_numbers_become_zero() {
        assert_eq!(number(f64::NAN), "0");
        assert_eq!(number(f64::INFINITY), "0");
        assert_eq!(number(f64::NEG_INFINITY), "0");
    }

    #[test]
    fn writer_builds_nested_structures() {
        let mut w = Writer::new();
        w.begin_object();
        w.key("a").value_int(1);
        w.key("b")
            .begin_array()
            .value_str("x")
            .value_bool(true)
            .value_f64(2.5)
            .end_array();
        w.key("c")
            .begin_object()
            .key("d")
            .value_str("e")
            .end_object();
        w.key("empty").begin_array().end_array();
        w.end_object();
        assert_eq!(
            w.as_str(),
            r#"{"a":1,"b":["x",true,2.5],"c":{"d":"e"},"empty":[]}"#
        );
    }

    #[test]
    fn writer_bbox_writes_four_numbers() {
        let mut w = Writer::new();
        w.begin_array().bbox(1.0, 2.0, 3.5, 4.0).end_array();
        assert_eq!(w.into_string(), "[[1,2,3.5,4]]");
    }
}
