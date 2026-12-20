// Static HTML report: one self-contained file, no scripts and no external requests. Every PDF-derived string
// is escaped. The page render is embedded as a base64 PNG and the detected boxes are drawn as an inline SVG.
#pragma once

#include <string>
#include <string_view>
#include <vector>

#include "dpdf/model.hpp"

namespace dpdf_demo::html {

// Escapes & < > " ' for text and attribute values.
std::string escape(std::string_view s);

// The complete report for one or more documents. `generated` is a timestamp text shown in the header.
std::string report(const std::vector<DocData>& docs, std::string_view generated);

}  // namespace dpdf_demo::html
