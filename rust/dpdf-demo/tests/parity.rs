//! Parity of the C++ and the Rust demo: both CLIs run on the same PDFs and must write the same JSON, CSV and
//! PNG files (see `Docs/JsonSchema.md`). The test skips with a message when the C++ binary is not built.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

const TS: &str = "20260101_120000";
/// Doubles in the JSON and CSV may differ by this much (they are written with 3 decimals).
const TOLERANCE: f64 = 0.0005;

fn rust_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_dpdf-demo"))
}

/// `DPDF_CPP_BIN`, or `cpp/build/dpdf-demo` below the project root.
fn cpp_bin() -> PathBuf {
    match std::env::var_os("DPDF_CPP_BIN") {
        Some(p) if !p.is_empty() => PathBuf::from(p),
        _ => Path::new(env!("CARGO_MANIFEST_DIR")).join("../../cpp/build/dpdf-demo"),
    }
}

fn work_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dpdf_parity_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(bin: &Path, args: &[&str]) {
    let out = Command::new(bin)
        .args(args)
        .output()
        .unwrap_or_else(|e| panic!("cannot start {}: {e}", bin.display()));
    assert!(
        out.status.success(),
        "{} {:?} failed:\n{}",
        bin.display(),
        args,
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Splits a text into a skeleton (every number replaced by `#`) and its numbers.
fn split_numbers(text: &str) -> (String, Vec<f64>) {
    let b = text.as_bytes();
    let (mut skeleton, mut numbers) = (String::new(), Vec::new());
    let mut i = 0;
    while i < b.len() {
        let starts =
            b[i].is_ascii_digit() || (b[i] == b'-' && i + 1 < b.len() && b[i + 1].is_ascii_digit());
        if starts {
            let mut j = i + 1;
            while j < b.len() && (b[j].is_ascii_digit() || b[j] == b'.') {
                j += 1;
            }
            // a run such as `1.2.3` is not a number: keep the text
            if let Ok(n) = text[i..j].parse::<f64>() {
                numbers.push(n);
                skeleton.push('#');
                i = j;
                continue;
            }
        }
        // copy one whole character
        let ch = text[i..].chars().next().unwrap();
        skeleton.push(ch);
        i += ch.len_utf8();
    }
    (skeleton, numbers)
}

/// `Ok` when the texts are equal apart from numbers within `TOLERANCE`; `Err` says where they differ.
fn compare_text(a: &str, b: &str) -> Result<(), String> {
    let (sa, na) = split_numbers(a);
    let (sb, nb) = split_numbers(b);
    if sa != sb {
        let at = sa
            .chars()
            .zip(sb.chars())
            .position(|(x, y)| x != y)
            .unwrap_or(sa.len().min(sb.len()));
        let from = at.saturating_sub(40);
        let near = |s: &str| s.chars().skip(from).take(100).collect::<String>();
        return Err(format!(
            "text differs near position {at}:\n  C++:  {}\n  Rust: {}",
            near(&sa),
            near(&sb)
        ));
    }
    for (i, (x, y)) in na.iter().zip(&nb).enumerate() {
        if (x - y).abs() > TOLERANCE {
            return Err(format!("number {i} differs: {x} and {y}"));
        }
    }
    Ok(())
}

/// A file name mapped to its bytes, for every file of a folder.
fn read_folder(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .filter(|e| e.path().is_file())
        .map(|e| {
            (
                e.file_name().to_string_lossy().into_owned(),
                std::fs::read(e.path()).unwrap(),
            )
        })
        .collect()
}

fn normalised(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .replace("dpdf-demo-cpp", "GENERATOR")
        .replace("dpdf-demo-rust", "GENERATOR")
}

#[test]
fn the_cpp_and_the_rust_demo_write_the_same_files() {
    let cpp = cpp_bin();
    if !cpp.exists() {
        eprintln!(
            "SKIPPED parity test: {} not found (build the C++ demo with tests/run_tests.sh or set DPDF_CPP_BIN)",
            cpp.display()
        );
        return;
    }
    let rust = rust_bin();
    let root = work_dir("run");
    let input = root.join("input");
    let fixtures = root.join("fixtures");

    // The fixtures come from the Rust demo; both demos then read the same PDFs.
    run(
        &rust,
        &[
            "generate",
            "--out",
            fixtures.to_str().unwrap(),
            "--timestamp",
            TS,
        ],
    );
    std::fs::create_dir_all(&input).unwrap();
    for entry in std::fs::read_dir(&fixtures).unwrap().flatten() {
        std::fs::copy(entry.path(), input.join(entry.file_name())).unwrap();
    }

    let (out_cpp, out_rust) = (root.join("out_cpp"), root.join("out_rust"));
    for (bin, out) in [(&cpp, &out_cpp), (&rust, &out_rust)] {
        run(
            bin,
            &[
                "demo",
                "--input",
                input.to_str().unwrap(),
                "--out",
                out.to_str().unwrap(),
                "--timestamp",
                TS,
            ],
        );
    }

    let (files_cpp, files_rust) = (read_folder(&out_cpp), read_folder(&out_rust));
    let names = |m: &BTreeMap<String, Vec<u8>>| m.keys().cloned().collect::<Vec<_>>();
    assert_eq!(
        names(&files_cpp),
        names(&files_rust),
        "the demos write different file names"
    );
    assert!(
        files_cpp.len() >= 20,
        "too few output files: {}",
        files_cpp.len()
    );

    let mut compared = 0;
    for (name, bytes_cpp) in &files_cpp {
        let bytes_rust = &files_rust[name];
        if name.ends_with(".json") || name.ends_with(".csv") {
            if let Err(why) = compare_text(&normalised(bytes_cpp), &normalised(bytes_rust)) {
                panic!("{name}: {why}");
            }
        } else if name.ends_with(".png") {
            assert_eq!(bytes_cpp, bytes_rust, "{name}: PNG bytes differ");
        } else {
            continue; // report.html names the implementation
        }
        compared += 1;
    }
    assert!(compared >= 15, "compared only {compared} files");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_raw_pdf_writers_write_the_same_bytes() {
    let cpp = cpp_bin();
    if !cpp.exists() {
        eprintln!("SKIPPED parity test: {} not found", cpp.display());
        return;
    }
    let root = work_dir("writers");
    let (a, b) = (root.join("cpp"), root.join("rust"));
    run(
        &cpp,
        &["generate", "--out", a.to_str().unwrap(), "--timestamp", TS],
    );
    run(
        &rust_bin(),
        &["generate", "--out", b.to_str().unwrap(), "--timestamp", TS],
    );
    let name = format!("{TS}_ruled_table.pdf");
    assert_eq!(
        std::fs::read(a.join(&name)).unwrap(),
        std::fs::read(b.join(&name)).unwrap(),
        "the ruled-table PDFs differ"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn compare_text_accepts_small_number_differences_only() {
    assert!(compare_text("[1.0005,2]", "[1.0009,2]").is_ok());
    assert!(compare_text("[1.0,2]", "[1.1,2]").is_err());
    assert!(compare_text("\"a1\"", "\"a2\"").is_err());
    assert!(compare_text("\"ab\"", "\"ac\"").is_err());
    assert!(compare_text("-0.5,x", "-0.5,y").is_err());
    assert!(compare_text("2203.01017v2", "2203.01017v2").is_ok());
    assert!(compare_text("ünï 1", "ünï 1").is_ok());
}

#[test]
fn split_numbers_replaces_numbers_and_keeps_other_text() {
    let (skeleton, numbers) = split_numbers("a:-1.5,[2, 3.25]");
    assert_eq!(skeleton, "a:#,[#, #]");
    assert_eq!(numbers, vec![-1.5, 2.0, 3.25]);
}
