// Everything that uses docling-pdf: extraction into the plain data model, fixture generation with PdfEditor,
// the edit demo and the CLI commands.
#pragma once

#include <filesystem>
#include <string>
#include <vector>

#include "dpdf/model.hpp"
#include "dpdf/util.hpp"

namespace dpdf_demo {

struct ExtractOptions {
  bool render = true;      // render each page at `scale` and keep the PNG
  double scale = 1.0;      // multiples of 72 ppi
  bool timings = false;    // keep the library's timings (they differ on every run)
  int threads = 4;
};

// Parses one PDF into the data model. A document that cannot be loaded gives DocData::error, never an
// exception; a page that fails gives PageData::ok == false.
DocData extract_document(const std::filesystem::path& pdf, const ExtractOptions& options);

// The same for several PDFs with one parser (pages of all documents run on the same worker threads).
std::vector<DocData> extract_documents(const std::vector<std::filesystem::path>& pdfs, const ExtractOptions& options);

// Writes the three fixtures into `dir` (text_document.pdf, ruled_table.pdf, edited_document.pdf), with the
// file names prefixed by `ts_`. Returns the paths.
std::vector<std::filesystem::path> generate_fixtures(const std::filesystem::path& dir, const std::string& ts);

// Opens `source`, rotates page 1 by 90 degrees, stamps text on it, sets metadata and writes `out`; then parses
// `out` again and returns a summary that proves the changes. Throws docling_pdf::Error on failure.
std::string edit_document(const std::filesystem::path& source, const std::filesystem::path& out);

// Runs a command line (`argv[0]` is the program name) and returns the exit code. Output goes to `out`/`err`.
int run_cli(int argc, const char* const* argv, std::ostream& out, std::ostream& err);

}  // namespace dpdf_demo
