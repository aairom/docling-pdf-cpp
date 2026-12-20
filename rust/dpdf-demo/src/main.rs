//! `dpdf-demo`: the command line of the Rust docling-pdf demo.
use std::io::{stderr, stdout};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = dpdf_demo::run_cli(&args, &mut stdout(), &mut stderr());
    std::process::exit(code);
}
