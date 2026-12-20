//! docling-pdf demo: extraction into the plain data model, fixtures, editing and the CLI.
//!
//! The plain data model, the writers and the post-processing live in `dpdf-core`; this crate is the only
//! part that uses docling-pdf.

pub mod cli;
pub mod error;
pub mod extract;
pub mod fixtures;

pub use cli::run_cli;
pub use error::{Error, Result};
pub use extract::{extract_document, extract_documents, ExtractOptions};
pub use fixtures::{edit_document, generate_fixtures};
