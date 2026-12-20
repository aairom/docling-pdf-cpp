//! CSV writing with RFC 4180 quoting (fields with a comma, quote or line break are quoted, quotes doubled).
//! Rows end with LF.

/// One field, quoted when it needs it.
pub fn field(s: &str) -> String {
    if !s.contains([',', '"', '\r', '\n']) {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        if c == '"' {
            out.push('"');
        }
        out.push(c);
    }
    out.push('"');
    out
}

/// One row: the fields joined by commas, then LF.
pub fn row<S: AsRef<str>>(fields: &[S]) -> String {
    let mut out = String::new();
    for (i, f) in fields.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&field(f.as_ref()));
    }
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_fields_are_not_quoted() {
        assert_eq!(row(&["a", "b", "c"]), "a,b,c\n");
    }

    #[test]
    fn special_fields_are_quoted_and_quotes_doubled() {
        assert_eq!(field("a,b"), "\"a,b\"");
        assert_eq!(field("say \"hi\""), "\"say \"\"hi\"\"\"");
        assert_eq!(field("two\nlines"), "\"two\nlines\"");
        assert_eq!(field(""), "");
    }

    #[test]
    fn row_accepts_owned_strings() {
        let fields = vec!["x".to_string(), "y,z".to_string()];
        assert_eq!(row(&fields), "x,\"y,z\"\n");
    }
}
