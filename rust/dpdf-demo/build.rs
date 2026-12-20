// The rpath for this crate's binary and tests: `rustc-link-arg` does not propagate from docling-pdf-sys, and
// DYLD_LIBRARY_PATH does not survive a SIP-protected shell (the workaround the docling-pdf docs describe).
use std::env;

fn main() {
    println!("cargo:rerun-if-env-changed=DOCLING_PDF_LIB_DIR");
    // docling-pdf-sys exports its library directory to dependants.
    let dir = env::var("DEP_DOCLING_PDF_LIB_DIR")
        .or_else(|_| env::var("DOCLING_PDF_LIB_DIR"))
        .expect(
            "DOCLING_PDF_LIB_DIR is not set (run scripts/build_lib.sh and use tests/run_tests.sh)",
        );
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        println!("cargo:rustc-link-arg=-Wl,-rpath,{dir}");
    }
}
