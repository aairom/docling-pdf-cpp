//! The demo's error type. It has no dependencies; it wraps the errors of docling-pdf, the standard library and
//! the demo's own writers, and maps them to the CLI exit codes (1 error, 3 password).

use std::fmt;

use dpdf_core::pdfwriter::PdfWriterError;
use dpdf_core::png::PngError;

/// Exit code of a failed command.
pub const EXIT_ERROR: i32 = 1;
/// Exit code of a usage error (unknown command, missing argument, bad option).
pub const EXIT_USAGE: i32 = 2;
/// Exit code of an encrypted PDF whose password is missing or wrong.
pub const EXIT_PASSWORD: i32 = 3;

#[derive(Debug)]
pub enum Error {
    /// An error of the docling-pdf library.
    Library(docling_pdf::Error),
    /// A file could not be read or written.
    Io(std::io::Error),
    /// The fixture PDF writer was misused.
    PdfWriter(PdfWriterError),
    /// The PNG encoder rejected its input.
    Png(PngError),
    /// Any other failure, with a message.
    Message(String),
}

impl Error {
    pub fn message(text: impl Into<String>) -> Error {
        Error::Message(text.into())
    }

    /// The process exit code for this error.
    pub fn exit_code(&self) -> i32 {
        match self {
            Error::Library(e) if e.kind == docling_pdf::ErrorKind::Password => EXIT_PASSWORD,
            _ => EXIT_ERROR,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Library(e) => write!(f, "{e}"),
            Error::Io(e) => write!(f, "{e}"),
            Error::PdfWriter(e) => write!(f, "{e}"),
            Error::Png(e) => write!(f, "{e}"),
            Error::Message(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Library(e) => Some(e),
            Error::Io(e) => Some(e),
            Error::PdfWriter(e) => Some(e),
            Error::Png(e) => Some(e),
            Error::Message(_) => None,
        }
    }
}

impl From<docling_pdf::Error> for Error {
    fn from(e: docling_pdf::Error) -> Error {
        Error::Library(e)
    }
}

impl From<&docling_pdf::Error> for Error {
    fn from(e: &docling_pdf::Error) -> Error {
        Error::Library(e.clone())
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Error {
        Error::Io(e)
    }
}

impl From<PdfWriterError> for Error {
    fn from(e: PdfWriterError) -> Error {
        Error::PdfWriter(e)
    }
}

impl From<PngError> for Error {
    fn from(e: PngError) -> Error {
        Error::Png(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_codes_map_the_error_kind() {
        assert_eq!(Error::message("x").exit_code(), EXIT_ERROR);
        let io = Error::from(std::io::Error::other("disk"));
        assert_eq!(io.exit_code(), EXIT_ERROR);
        assert_eq!(io.to_string(), "disk");
        let w = Error::from(PdfWriterError::NoPages);
        assert!(w.to_string().contains("at least one page"));
        let p = Error::from(PngError::EmptyImage);
        assert!(p.to_string().contains("empty"));
    }

    #[test]
    fn a_source_is_reported_for_wrapped_errors() {
        use std::error::Error as _;
        assert!(Error::from(PdfWriterError::NoPages).source().is_some());
        assert!(Error::message("m").source().is_none());
    }
}
