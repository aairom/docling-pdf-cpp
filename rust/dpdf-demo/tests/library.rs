//! Tests that need the installed docling-pdf: fixture generation, extraction, structure detection on a real
//! ruled table, editing and the CLI. They write below the system temp folder.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use dpdf_demo::{
    edit_document, extract_document, extract_documents, generate_fixtures, run_cli, ExtractOptions,
};

/// A fresh, empty work folder per call.
fn work_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dpdf_rs_it_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The generated fixtures, made once and shared by the tests.
fn fixtures() -> &'static Vec<PathBuf> {
    static PATHS: OnceLock<Vec<PathBuf>> = OnceLock::new();
    PATHS.get_or_init(|| generate_fixtures(&work_dir("fixtures"), "t").unwrap())
}

fn no_render() -> ExtractOptions {
    ExtractOptions {
        render: false,
        threads: 2,
        ..ExtractOptions::default()
    }
}

/// Runs the CLI; returns the exit code, stdout and stderr.
fn run(args: &[&str]) -> (i32, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run_cli(args, &mut out, &mut err);
    (
        code,
        String::from_utf8_lossy(&out).into_owned(),
        String::from_utf8_lossy(&err).into_owned(),
    )
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

#[test]
fn generate_fixtures_writes_three_pdfs() {
    let paths = fixtures();
    assert_eq!(paths.len(), 3);
    for p in paths {
        assert!(p.exists());
        assert!(std::fs::metadata(p).unwrap().len() > 100);
    }
}

#[test]
fn text_document_has_three_pages_text_and_metadata() {
    let doc = extract_document(&fixtures()[0], &no_render());
    assert!(doc.error.is_empty(), "{}", doc.error);
    assert_eq!(doc.page_count, 3);
    assert_eq!(doc.pages.len(), 3);
    assert!(doc.pages[0].ok);
    assert!(doc.pages[0].text.contains("Quarterly Report"));
    assert!(doc.pages[2].text.contains("Conclusions"));
    assert!((doc.pages[0].width - 612.0).abs() < 0.01);
    assert!((doc.pages[0].height - 792.0).abs() < 0.01);
    assert!(!doc.pages[0].words.is_empty());
    assert!(!doc.pages[0].lines.is_empty());
    assert!(doc
        .info
        .iter()
        .any(|(k, v)| k == "Title" && v == "docling-pdf demo document"));
}

#[test]
fn pages_are_sorted_and_words_carry_boxes() {
    let doc = extract_document(&fixtures()[0], &no_render());
    for (i, p) in doc.pages.iter().enumerate() {
        assert_eq!(p.number, i as i32 + 1);
    }
    for w in &doc.pages[0].words {
        assert!(w.bbox.x1 > w.bbox.x0);
        assert!(w.bbox.y1 > w.bbox.y0);
    }
}

#[test]
fn ruled_table_lines_and_a_4x3_table_are_found() {
    let doc = extract_document(&fixtures()[1], &no_render());
    assert!(doc.error.is_empty(), "{}", doc.error);
    assert_eq!(doc.page_count, 1);
    let p = &doc.pages[0];
    assert!(p.horizontal_lines.len() >= 5);
    assert!(p.vertical_lines.len() >= 4);
    assert_eq!(p.structure.tables.len(), 1);
    let t = &p.structure.tables[0];
    assert_eq!((t.rows, t.cols), (4, 3));
    assert_eq!(t.cells[0], ["Product", "Units", "Price"]);
    assert_eq!(t.cells[3], ["Gizmo", "8", "99.90"]);
    let blocks: Vec<String> = p.structure.blocks.iter().map(|b| b.text()).collect();
    assert_eq!(
        blocks,
        ["Inventory", "Stock levels by product.", "Prices in EUR."]
    );
}

#[test]
fn rendering_gives_a_png_per_page() {
    let options = ExtractOptions {
        threads: 2,
        ..ExtractOptions::default()
    };
    let doc = extract_document(&fixtures()[0], &options);
    assert_eq!(doc.pages.len(), 3);
    for p in &doc.pages {
        assert!(p.png.len() > 8);
        assert_eq!(&p.png[1..4], b"PNG");
    }
}

#[test]
fn a_missing_file_gives_an_error_in_the_data_and_no_panic() {
    let doc = extract_document(Path::new("does-not-exist.pdf"), &no_render());
    assert!(!doc.error.is_empty());
    assert!(doc.pages.is_empty());
}

#[test]
fn several_documents_share_one_parser() {
    let paths = [
        fixtures()[0].clone(),
        PathBuf::from("missing.pdf"),
        fixtures()[1].clone(),
    ];
    let docs = extract_documents(&paths, &no_render());
    assert_eq!(docs.len(), 3);
    assert!(docs[0].error.is_empty());
    assert!(!docs[1].error.is_empty());
    assert!(docs[2].error.is_empty());
    assert_eq!(docs[0].pages.len(), 3);
}

#[test]
fn pages_can_be_read_on_several_threads() {
    // Page is Send + Sync: the same extraction runs from several threads at once.
    let handles: Vec<_> = (0..4)
        .map(|_| {
            let pdf = fixtures()[0].clone();
            std::thread::spawn(move || extract_document(&pdf, &no_render()).pages.len())
        })
        .collect();
    for h in handles {
        assert_eq!(h.join().unwrap(), 3);
    }
}

#[test]
fn edit_document_rotates_stamps_and_sets_the_producer() {
    let out = work_dir("edit").join("edited.pdf");
    let summary = edit_document(&fixtures()[0], &out).unwrap();
    assert!(out.exists());
    assert!(summary.contains("page 1 rotation: 90"), "{summary}");
    assert!(summary.contains("stamp found: yes"), "{summary}");
    assert!(summary.contains("producer: dpdf-demo edit"), "{summary}");
}

#[test]
fn edit_document_reports_a_missing_source_as_an_error() {
    let out = work_dir("edit-missing").join("x.pdf");
    assert!(edit_document(Path::new("nope.pdf"), &out).is_err());
}

#[test]
fn cli_version_usage_and_unknown_command() {
    let pdf = s(&fixtures()[0]).to_string();
    assert!(run(&["version"]).1.contains("docling-pdf"));
    assert_eq!(run(&[]).0, 2);
    assert_eq!(run(&["nonsense", &pdf]).0, 2);
    assert_eq!(run(&["info"]).0, 2);
    assert_eq!(run(&["info", &pdf, "--scale", "abc"]).0, 2);
    assert_eq!(run(&["render", &pdf, "--scale", "0"]).0, 2);
}

#[test]
fn cli_info_text_cells_shapes_images_and_structure() {
    let pdf = s(&fixtures()[1]).to_string();
    let (code, out, _) = run(&["info", &pdf]);
    assert_eq!(code, 0);
    assert!(out.contains("\"page_count\":1"));
    assert!(run(&["text", &pdf]).1.contains("Widget"));
    assert!(run(&["cells", &pdf]).1.contains("page_number"));
    let (code, out, _) = run(&["cells", &pdf, "--kind", "lines", "--format", "json"]);
    assert_eq!(code, 0);
    assert!(out.starts_with('['));
    assert!(run(&["shapes", &pdf]).1.contains("line_width"));
    assert_eq!(run(&["images", &pdf]).0, 0);
    let (code, out, _) = run(&["structure", &pdf]);
    assert_eq!(code, 0);
    assert!(out.contains("demo-postprocessing"));
    assert!(out.contains("Gizmo"));
}

#[test]
fn cli_a_missing_pdf_exits_with_1() {
    let (code, _, err) = run(&["info", "none.pdf"]);
    assert_eq!(code, 1);
    assert!(err.contains("error"));
}

#[test]
fn cli_render_report_and_edit_write_timestamped_files_and_never_overwrite() {
    let out_dir = work_dir("cli-out");
    let o = s(&out_dir).to_string();
    let pdf = s(&fixtures()[0]).to_string();
    assert_eq!(
        run(&["render", &pdf, "--out", &o, "--timestamp", "T1"]).0,
        0
    );
    assert!(out_dir.join("T1_t_text_document_page1.png").exists());
    assert_eq!(
        run(&["report", &pdf, "--html", "--out", &o, "--timestamp", "T1"]).0,
        0
    );
    assert!(out_dir.join("T1_t_text_document.json").exists());
    assert!(out_dir.join("T1_t_text_document_report.html").exists());
    assert_eq!(
        run(&["report", &pdf, "--out", &o, "--timestamp", "T1"]).0,
        0
    );
    assert!(out_dir.join("T1_t_text_document_2.json").exists());
    assert_eq!(run(&["edit", &pdf, "--out", &o, "--timestamp", "T1"]).0, 0);
    assert!(out_dir.join("T1_t_text_document_edited.pdf").exists());
}

#[test]
fn cli_demo_with_an_empty_input_folder_generates_fixtures_and_every_output() {
    let in_dir = work_dir("demo-in");
    let out_dir = work_dir("demo-out");
    let (code, out, _) = run(&[
        "demo",
        "--input",
        s(&in_dir),
        "--out",
        s(&out_dir),
        "--timestamp",
        "20260101_120000",
    ]);
    assert_eq!(code, 0);
    assert!(out.contains("generating the demo fixtures"));
    for name in [
        "20260101_120000_report.html",
        "20260101_120000_ruled_table.json",
        "20260101_120000_ruled_table_tables.csv",
        "20260101_120000_ruled_table_page1.png",
    ] {
        assert!(out_dir.join(name).exists(), "{name}");
    }
    let html = std::fs::read_to_string(out_dir.join("20260101_120000_report.html")).unwrap();
    assert!(html.contains("<html"));
    assert!(!html.contains("<script"));
    let json = std::fs::read_to_string(out_dir.join("20260101_120000_ruled_table.json")).unwrap();
    assert!(json.contains("\"generator\":\"dpdf-demo-rust\""));
}

#[test]
fn cli_batch_reads_the_input_folder_recursively() {
    let in_dir = work_dir("batch-in");
    let out_dir = work_dir("batch-out");
    std::fs::create_dir_all(in_dir.join("sub").join("deeper")).unwrap();
    std::fs::copy(
        &fixtures()[1],
        in_dir.join("sub").join("deeper").join("a.pdf"),
    )
    .unwrap();
    let (i, o) = (s(&in_dir).to_string(), s(&out_dir).to_string());
    assert_eq!(
        run(&["batch", "--input", &i, "--out", &o, "--timestamp", "T3"]).0,
        0
    );
    assert!(out_dir.join("T3_a.json").exists());
    assert!(out_dir.join("T3_batch_summary.csv").exists());
    assert_eq!(
        run(&["batch", "--input", "no-such-folder", "--out", &o]).0,
        2
    );
}
