//! Small helpers shared by the CLI: command line parsing, timestamped output names (io-folders convention),
//! recursive input discovery and file IO. No docling-pdf types.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// `YYYYmmdd_HHMMSS` for a Unix time in UTC.
pub fn format_timestamp(unix_seconds: i64) -> String {
    let days = unix_seconds.div_euclid(86_400);
    let secs = unix_seconds.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}{m:02}{d:02}_{:02}{:02}{:02}",
        secs / 3600,
        secs % 3600 / 60,
        secs % 60
    )
}

/// The current time as `YYYYmmdd_HHMMSS`. The standard library has no local time zone, so this is UTC; use
/// `--timestamp` to set another value.
pub fn timestamp() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    format_timestamp(now)
}

/// `dir/<ts>_<name>.<ext>`; never overwrites: an existing name gets `_2`, `_3`, ... before the extension.
pub fn output_path(dir: &Path, ts: &str, name: &str, ext: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let mut p = dir.join(format!("{ts}_{name}.{ext}"));
    let mut n = 2;
    while p.exists() {
        p = dir.join(format!("{ts}_{name}_{n}.{ext}"));
        n += 1;
    }
    Ok(p)
}

pub fn is_pdf(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
}

/// Every `.pdf` below `root`, recursively and sorted. A missing folder gives an empty list.
pub fn discover_pdfs(root: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            // `metadata` follows links, like the C++ recursive iterator's is_regular_file
            match fs::metadata(&path) {
                Ok(m) if m.is_dir() => walk(&path, out),
                Ok(m) if m.is_file() && is_pdf(&path) => out.push(path),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(root, &mut out);
    out.sort();
    out
}

pub fn write_file(p: &Path, data: impl AsRef<[u8]>) -> io::Result<()> {
    if let Some(parent) = p.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    fs::write(p, data)
}

/// `<command> [positional...] [--key value | --flag | --key=value]`.
#[derive(Debug, Default, PartialEq)]
pub struct Args {
    pub command: String,
    pub positional: Vec<String>,
    pub options: BTreeMap<String, String>,
}

impl Args {
    pub fn has(&self, key: &str) -> bool {
        self.options.contains_key(key)
    }

    pub fn get<'a>(&'a self, key: &str, fallback: &'a str) -> &'a str {
        self.options.get(key).map_or(fallback, String::as_str)
    }

    /// A numeric option; `Err` carries the message for a value that is not a number.
    pub fn number(&self, key: &str, fallback: f64) -> Result<f64, String> {
        match self.options.get(key) {
            None => Ok(fallback),
            Some(v) => v
                .parse::<f64>()
                .ok()
                .filter(|n| !v.is_empty() && !v.starts_with('+') && n.is_finite())
                .ok_or_else(|| format!("--{key} needs a number, got '{v}'")),
        }
    }
}

/// An option followed by a value that does not start with `--` takes it; otherwise it is a flag (`true`).
/// `args` does not include the program name.
pub fn parse_args<S: AsRef<str>>(args: &[S]) -> Args {
    let mut a = Args::default();
    let mut i = 0;
    while i < args.len() {
        let tok = args[i].as_ref();
        if tok.starts_with("--") && tok.len() > 2 {
            let key = &tok[2..];
            if let Some((k, v)) = key.split_once('=') {
                a.options.insert(k.to_string(), v.to_string());
            } else if i + 1 < args.len() && !args[i + 1].as_ref().starts_with("--") {
                i += 1;
                a.options
                    .insert(key.to_string(), args[i].as_ref().to_string());
            } else {
                a.options.insert(key.to_string(), "true".to_string());
            }
        } else if a.command.is_empty() {
            a.command = tok.to_string();
        } else {
            a.positional.push(tok.to_string());
        }
        i += 1;
    }
    a
}

/// Environment variable or fallback.
pub fn env_or(name: &str, fallback: &str) -> String {
    match std::env::var(name) {
        Ok(v) if !v.is_empty() => v,
        _ => fallback.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("dpdf_rs_test_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        base
    }

    #[test]
    fn parse_args_reads_command_positionals_options_and_flags() {
        let a = parse_args(&["report", "a.pdf", "--out", "o", "--html", "--scale=2"]);
        assert_eq!(a.command, "report");
        assert_eq!(a.positional, vec!["a.pdf"]);
        assert_eq!(a.get("out", ""), "o");
        assert!(a.has("html"));
        assert_eq!(a.number("scale", 1.0), Ok(2.0));
        assert_eq!(a.number("missing", 7.0), Ok(7.0));
    }

    #[test]
    fn a_non_numeric_number_option_is_an_error() {
        let a = parse_args(&["cmd", "--scale", "abc"]);
        assert!(a.number("scale", 1.0).is_err());
        let b = parse_args(&["cmd", "--scale", "1x"]);
        assert!(b.number("scale", 1.0).is_err());
    }

    #[test]
    fn timestamp_has_the_shape_and_known_values() {
        assert_eq!(format_timestamp(0), "19700101_000000");
        assert_eq!(format_timestamp(1_767_225_600), "20260101_000000");
        assert_eq!(format_timestamp(951_827_696), "20000229_123456"); // a leap day
        let now = timestamp();
        assert_eq!(now.len(), 15);
        assert_eq!(now.as_bytes()[8], b'_');
    }

    #[test]
    fn output_path_never_overwrites_an_existing_file() {
        let dir = scratch("output_path");
        let first = output_path(&dir, "20260101_000000", "report", "json").unwrap();
        assert_eq!(first.file_name().unwrap(), "20260101_000000_report.json");
        write_file(&first, "x").unwrap();
        let second = output_path(&dir, "20260101_000000", "report", "json").unwrap();
        assert_eq!(second.file_name().unwrap(), "20260101_000000_report_2.json");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn discover_pdfs_is_recursive_sorted_and_case_insensitive() {
        let dir = scratch("discover");
        write_file(&dir.join("b.pdf"), "x").unwrap();
        write_file(&dir.join("sub").join("a.PDF"), "x").unwrap();
        write_file(&dir.join("note.txt"), "x").unwrap();
        write_file(&dir.join(".gitkeep"), "").unwrap();
        let found = discover_pdfs(&dir);
        assert_eq!(found.len(), 2);
        assert!(found[0] < found[1]);
        assert!(discover_pdfs(&dir.join("nope")).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn env_or_uses_the_fallback_for_unset_variables() {
        assert_eq!(env_or("DPDF_SURELY_NOT_SET_12345", "fallback"), "fallback");
    }
}
