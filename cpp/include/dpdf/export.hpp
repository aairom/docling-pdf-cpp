// JSON and CSV export of the extracted data (no docling-pdf types).
#pragma once

#include <string>

#include "dpdf/model.hpp"

namespace dpdf_demo::exporter {

inline constexpr int kSchemaVersion = 1;

// One JSON document per PDF (schema in Docs/JsonSchema.md). `generator` names the implementation.
// Timings and PNG data are left out so the C++ and Rust documents of the same PDF are identical.
std::string to_json(const DocData& doc, const std::string& generator);

// CSV exports, a header row and then one row per item, `page_number` first. Failed pages are skipped.
std::string csv_cells(const DocData& doc, bool lines);  // words or lines
std::string csv_shapes(const DocData& doc);
std::string csv_images(const DocData& doc);
std::string csv_tables(const DocData& doc);  // one row per table cell: page_number,table,row,col,text

}  // namespace dpdf_demo::exporter
