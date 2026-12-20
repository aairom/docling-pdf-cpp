//! The command line: the same commands, options and exit codes as the C++ demo.
//!
//! `run_cli` takes the arguments without the program name and two writers, so tests can capture the output.

use std::io::Write;
use std::path::{Path, PathBuf};

use dpdf_core::csv;
use dpdf_core::export;
use dpdf_core::html;
use dpdf_core::json::Writer;
use dpdf_core::model::DocData;
use dpdf_core::util::{
    discover_pdfs, env_or, output_path, parse_args, timestamp, write_file, Args,
};

use crate::error::{Error, Result, EXIT_ERROR, EXIT_PASSWORD, EXIT_USAGE};
use crate::extract::{extract_document, extract_documents, ExtractOptions};
use crate::fixtures::{edit_document, generate_fixtures};

/// The `generator` field of the JSON documents (the C++ demo writes `dpdf-demo-cpp`).
pub const GENERATOR: &str = "dpdf-demo-rust";

/// Names the program in the HTML report header.
const IMPLEMENTATION: &str = "Rust demo";

const USAGE: &str = "dpdf-demo (Rust): a demonstration of docling-pdf

Usage: dpdf-demo <command> [pdf] [options]

Commands:
  version                 print the demo and library versions
  generate                write the three fixture PDFs
  info <pdf>              document info as JSON
  text <pdf>              plain text of every page
  cells <pdf>             word cells as CSV (--kind words|lines, --format csv|json)
  shapes <pdf>            shapes as CSV
  images <pdf>            images as CSV
  render <pdf>            one PNG per page
  edit <pdf>              rotate page 1, stamp text, write and verify
  structure <pdf>         reading order and ruled tables as JSON (demo post-processing)
  report <pdf>            JSON report file (--html also writes the HTML report)
  batch                   JSON report of every PDF found below the input folder
  demo                    everything: JSON, CSV, PNG and HTML for every PDF (fixtures if input is empty)

Options:
  --input <dir>           input folder (default: input)
  --out <dir>             output folder (default: output)
  --scale <n>             render scale, 1 = 72 ppi (default: 1)
  --threads <n>           worker threads (default: 4, env DPDF_THREADS)
  --timestamp <ts>        fixed timestamp for output names (default: now)
  --html                  also write the HTML report (report command)
";

struct Context<'a> {
    input_dir: PathBuf,
    out_dir: PathBuf,
    ts: String,
    extract: ExtractOptions,
    out: &'a mut dyn Write,
    err: &'a mut dyn Write,
}

impl Context<'_> {
    fn usage_error(&mut self, message: &str) -> i32 {
        let _ = write!(self.err, "error: {message}\n\n{USAGE}");
        EXIT_USAGE
    }

    /// Writes `data` to a new timestamped file and prints its path.
    fn write_named(&mut self, name: &str, ext: &str, data: impl AsRef<[u8]>) -> Result<PathBuf> {
        let path = output_path(&self.out_dir, &self.ts, name, ext)?;
        write_file(&path, data)?;
        let _ = writeln!(self.out, "wrote {}", path.display());
        Ok(path)
    }
}

/// The file name without extension and without a leading `YYYYmmdd_HHMMSS_` timestamp, so fixture names
/// stay short.
pub fn stem_of(p: &Path) -> String {
    let s = p
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let b = s.as_bytes();
    let stamped = b.len() > 16
        && b[8] == b'_'
        && b[15] == b'_'
        && b[..8].iter().all(u8::is_ascii_digit)
        && b[9..15].iter().all(u8::is_ascii_digit);
    if stamped {
        s[16..].to_string()
    } else {
        s
    }
}

fn pdfs_from(c: &Context, a: &Args) -> Vec<PathBuf> {
    match a.positional.first() {
        Some(p) => vec![PathBuf::from(p)],
        None => discover_pdfs(&c.input_dir),
    }
}

/// Writes JSON, CSV and PNG files for one document.
fn write_document_outputs(c: &mut Context, doc: &DocData, stem: &str) -> Result<()> {
    c.write_named(stem, "json", export::to_json(doc, GENERATOR))?;
    if !doc.error.is_empty() {
        return Ok(());
    }
    c.write_named(
        &format!("{stem}_words"),
        "csv",
        export::csv_cells(doc, false),
    )?;
    c.write_named(
        &format!("{stem}_lines"),
        "csv",
        export::csv_cells(doc, true),
    )?;
    c.write_named(&format!("{stem}_shapes"), "csv", export::csv_shapes(doc))?;
    c.write_named(&format!("{stem}_images"), "csv", export::csv_images(doc))?;
    c.write_named(&format!("{stem}_tables"), "csv", export::csv_tables(doc))?;
    for p in &doc.pages {
        if p.ok && !p.png.is_empty() {
            c.write_named(&format!("{stem}_page{}", p.number), "png", &p.png)?;
        }
    }
    Ok(())
}

fn command_demo(c: &mut Context, a: &Args) -> Result<i32> {
    let mut pdfs = pdfs_from(c, a);
    if pdfs.is_empty() {
        let _ = writeln!(
            c.out,
            "no PDF found in {}: generating the demo fixtures",
            c.input_dir.display()
        );
        pdfs = generate_fixtures(&c.out_dir, &c.ts)?;
        for p in &pdfs {
            let _ = writeln!(c.out, "wrote {}", p.display());
        }
    }
    c.extract.render = true;
    let docs = extract_documents(&pdfs, &c.extract);
    for (doc, pdf) in docs.iter().zip(&pdfs) {
        write_document_outputs(c, doc, &stem_of(pdf))?;
    }
    let report = html::report(&docs, &c.ts, IMPLEMENTATION);
    c.write_named("report", "html", report)?;
    Ok(if docs.iter().any(|d| !d.error.is_empty()) {
        EXIT_ERROR
    } else {
        0
    })
}

fn command_batch(c: &mut Context) -> Result<i32> {
    let pdfs = discover_pdfs(&c.input_dir);
    if pdfs.is_empty() {
        let message = format!("no PDF found in {}", c.input_dir.display());
        return Ok(c.usage_error(&message));
    }
    c.extract.render = false;
    let docs = extract_documents(&pdfs, &c.extract);
    let mut summary = String::from("file,pages,words,lines,shapes,images,tables,error\n");
    for (doc, pdf) in docs.iter().zip(&pdfs) {
        c.write_named(&stem_of(pdf), "json", export::to_json(doc, GENERATOR))?;
        let (mut words, mut lines, mut shapes, mut images, mut tables) = (0, 0, 0, 0, 0);
        for p in &doc.pages {
            words += p.words.len();
            lines += p.lines.len();
            shapes += p.shapes.len();
            images += p.images.len();
            tables += p.structure.tables.len();
        }
        summary.push_str(&csv::row(&[
            doc.file.clone(),
            doc.page_count.to_string(),
            words.to_string(),
            lines.to_string(),
            shapes.to_string(),
            images.to_string(),
            tables.to_string(),
            doc.error.clone(),
        ]));
    }
    c.write_named("batch_summary", "csv", summary)?;
    Ok(0)
}

fn info_json(doc: &DocData) -> String {
    let mut w = Writer::new();
    w.begin_object()
        .key("file")
        .value_str(&doc.file)
        .key("library_version")
        .value_str(&doc.library_version)
        .key("pdf_version")
        .value_str(&doc.pdf_version)
        .key("page_count")
        .value_int(i64::from(doc.page_count))
        .key("info")
        .begin_object();
    for (k, v) in &doc.info {
        w.key(k).value_str(v);
    }
    w.end_object().end_object();
    w.into_string()
}

fn cells_json(doc: &DocData, lines: bool) -> String {
    let mut w = Writer::new();
    w.begin_array();
    for p in &doc.pages {
        for cell in if lines { &p.lines } else { &p.words } {
            w.begin_object()
                .key("page_number")
                .value_int(i64::from(p.number))
                .key("text")
                .value_str(&cell.text)
                .key("box")
                .bbox(cell.bbox.x0, cell.bbox.y0, cell.bbox.x1, cell.bbox.y1)
                .end_object();
        }
    }
    w.end_array();
    w.into_string()
}

fn structure_json(doc: &DocData) -> String {
    let mut w = Writer::new();
    w.begin_object()
        .key("source")
        .value_str("demo-postprocessing")
        .key("pages")
        .begin_array();
    for p in &doc.pages {
        w.begin_object()
            .key("number")
            .value_int(i64::from(p.number))
            .key("blocks")
            .begin_array();
        for b in &p.structure.blocks {
            w.value_str(&b.text());
        }
        w.end_array().key("tables").begin_array();
        for t in &p.structure.tables {
            w.begin_object()
                .key("rows")
                .value_int(i64::try_from(t.rows).unwrap_or(0))
                .key("cols")
                .value_int(i64::try_from(t.cols).unwrap_or(0))
                .key("cells")
                .begin_array();
            for row in &t.cells {
                w.begin_array();
                for cell in row {
                    w.value_str(cell);
                }
                w.end_array();
            }
            w.end_array().end_object();
        }
        w.end_array().end_object();
    }
    w.end_array().end_object();
    w.into_string()
}

/// The commands that work on one PDF.
fn command_single(c: &mut Context, a: &Args, cmd: &str) -> Result<i32> {
    let Some(first) = a.positional.first() else {
        return Ok(c.usage_error(&format!("command '{cmd}' needs a PDF path")));
    };
    let pdf = PathBuf::from(first);

    if cmd == "edit" {
        let target = if a.has("to") {
            PathBuf::from(a.get("to", ""))
        } else {
            output_path(
                &c.out_dir,
                &c.ts,
                &format!("{}_edited", stem_of(&pdf)),
                "pdf",
            )?
        };
        if let Some(parent) = target.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?;
        }
        let summary = edit_document(&pdf, &target)?;
        let _ = write!(c.out, "{summary}");
        let _ = writeln!(c.out, "wrote {}", target.display());
        return Ok(0);
    }

    if !matches!(
        cmd,
        "info" | "text" | "cells" | "shapes" | "images" | "structure" | "render" | "report"
    ) {
        return Ok(c.usage_error(&format!("unknown command '{cmd}'")));
    }

    c.extract.render = cmd == "render" || cmd == "report";
    let doc = extract_document(&pdf, &c.extract);
    if !doc.error.is_empty() {
        let _ = writeln!(c.err, "error: {}", doc.error);
        return Ok(if doc.error.contains("assword") {
            EXIT_PASSWORD
        } else {
            EXIT_ERROR
        });
    }

    match cmd {
        "info" => {
            let _ = writeln!(c.out, "{}", info_json(&doc));
        }
        "text" => {
            for p in &doc.pages {
                if p.ok {
                    let _ = write!(c.out, "{}\u{c}", p.text);
                } else {
                    let _ = write!(c.out, "[page {} failed: {}]\u{c}", p.number, p.error);
                }
            }
            let _ = writeln!(c.out);
        }
        "cells" => {
            let lines = a.get("kind", "words") == "lines";
            if a.get("format", "csv") == "json" {
                let _ = writeln!(c.out, "{}", cells_json(&doc, lines));
            } else {
                let _ = write!(c.out, "{}", export::csv_cells(&doc, lines));
            }
        }
        "shapes" => {
            let _ = write!(c.out, "{}", export::csv_shapes(&doc));
        }
        "images" => {
            let _ = write!(c.out, "{}", export::csv_images(&doc));
        }
        "structure" => {
            let _ = writeln!(c.out, "{}", structure_json(&doc));
        }
        "render" => {
            for p in &doc.pages {
                if p.png.is_empty() {
                    let _ = writeln!(c.err, "page {}: not rendered", p.number);
                    continue;
                }
                c.write_named(
                    &format!("{}_page{}", stem_of(&pdf), p.number),
                    "png",
                    &p.png,
                )?;
            }
        }
        _ => {
            // report
            c.write_named(&stem_of(&pdf), "json", export::to_json(&doc, GENERATOR))?;
            if a.has("html") {
                let report = html::report(std::slice::from_ref(&doc), &c.ts, IMPLEMENTATION);
                c.write_named(&format!("{}_report", stem_of(&pdf)), "html", report)?;
            }
        }
    }
    Ok(0)
}

fn dispatch(c: &mut Context, a: &Args) -> Result<i32> {
    match a.command.as_str() {
        "version" => {
            let _ = writeln!(
                c.out,
                "dpdf-demo (Rust) with docling-pdf {}",
                docling_pdf::version()
            );
            Ok(0)
        }
        "generate" => {
            for p in generate_fixtures(&c.out_dir, &c.ts)? {
                let _ = writeln!(c.out, "wrote {}", p.display());
            }
            Ok(0)
        }
        "demo" => command_demo(c, a),
        "batch" => command_batch(c),
        cmd => command_single(c, a, cmd),
    }
}

/// Runs a command line (without the program name) and returns the exit code: 0 ok, 1 error, 2 usage error,
/// 3 password error.
pub fn run_cli<S: AsRef<str>>(args: &[S], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    // The library logs glyph and encoding warnings to stderr; the demo reports errors itself.
    let _ = docling_pdf::set_log_level(docling_pdf::LogLevel::Fatal);

    let a = parse_args(args);
    if a.command.is_empty() || a.command == "help" || a.has("help") {
        let _ = write!(out, "{USAGE}");
        return if a.command.is_empty() && !a.has("help") {
            EXIT_USAGE
        } else {
            0
        };
    }
    let mut c = Context {
        input_dir: PathBuf::from(a.get("input", "input")),
        out_dir: PathBuf::from(a.get("out", "output")),
        ts: a
            .options
            .get("timestamp")
            .cloned()
            .unwrap_or_else(timestamp),
        extract: ExtractOptions::default(),
        out,
        err,
    };

    let default_threads = env_or("DPDF_THREADS", "4").parse::<f64>().unwrap_or(4.0);
    let numbers = a
        .number("scale", 1.0)
        .and_then(|s| a.number("threads", default_threads).map(|t| (s, t)));
    match numbers {
        Err(message) => return c.usage_error(&message),
        Ok((scale, threads)) => {
            if scale <= 0.0 {
                return c.usage_error("--scale must be greater than 0");
            }
            if threads < 1.0 {
                return c.usage_error("--threads must be at least 1");
            }
            c.extract.scale = scale;
            c.extract.threads = threads.min(f64::from(i32::MAX)) as i32;
        }
    }

    match dispatch(&mut c, &a) {
        Ok(code) => code,
        Err(e) => report_failure(&mut c, &e),
    }
}

fn report_failure(c: &mut Context, e: &Error) -> i32 {
    let _ = writeln!(c.err, "error: {e}");
    e.exit_code()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stem_of_strips_a_real_timestamp_only() {
        assert_eq!(
            stem_of(Path::new("out/20260101_120000_ruled_table.pdf")),
            "ruled_table"
        );
        assert_eq!(
            stem_of(Path::new("T1_t_text_document.pdf")),
            "T1_t_text_document"
        );
        assert_eq!(stem_of(Path::new("2203.01017v2.pdf")), "2203.01017v2");
        assert_eq!(stem_of(Path::new("plain.pdf")), "plain");
    }

    #[test]
    fn info_and_cells_json_are_valid_shapes() {
        let doc = DocData {
            file: "a.pdf".into(),
            page_count: 1,
            info: vec![("Title".into(), "T\"q".into())],
            ..DocData::default()
        };
        let info = info_json(&doc);
        assert!(info.starts_with('{') && info.ends_with('}'));
        assert!(info.contains("\"Title\":\"T\\\"q\""));
        assert_eq!(cells_json(&doc, false), "[]");
        assert!(structure_json(&doc).contains("demo-postprocessing"));
    }

    #[test]
    fn usage_is_printed_for_help_and_is_an_error_for_no_command() {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert_eq!(run_cli::<&str>(&[], &mut out, &mut err), EXIT_USAGE);
        assert_eq!(run_cli(&["--help"], &mut out, &mut err), 0);
        assert_eq!(run_cli(&["help"], &mut out, &mut err), 0);
        assert!(String::from_utf8_lossy(&out).contains("Usage: dpdf-demo"));
    }

    #[test]
    fn bad_options_are_usage_errors() {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert_eq!(
            run_cli(&["info", "x.pdf", "--scale", "abc"], &mut out, &mut err),
            EXIT_USAGE
        );
        assert_eq!(
            run_cli(&["info", "x.pdf", "--scale", "0"], &mut out, &mut err),
            EXIT_USAGE
        );
        assert_eq!(
            run_cli(&["info", "x.pdf", "--threads", "0"], &mut out, &mut err),
            EXIT_USAGE
        );
        assert_eq!(run_cli(&["info"], &mut out, &mut err), EXIT_USAGE);
        assert_eq!(
            run_cli(&["nonsense", "x.pdf"], &mut out, &mut err),
            EXIT_USAGE
        );
    }
}
