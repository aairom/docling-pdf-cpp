//! Everything of the docling-pdf demo that does not need docling-pdf: the plain data model, the JSON and
//! CSV writers, the PNG encoder, the PDF writer for the ruled-table fixture, the demo post-processing
//! (reading order and ruled tables), the static HTML report and the command line helpers.
//!
//! This crate is the Rust twin of the C++ `dpdf_core` library: the same inputs give the same JSON, CSV and
//! PDF bytes.

pub mod csv;
pub mod export;
pub mod fixture;
pub mod html;
pub mod json;
pub mod model;
pub mod pdfwriter;
pub mod png;
pub mod structure;
pub mod util;
