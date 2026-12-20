// CSV writing with RFC 4180 quoting (fields with a comma, quote or line break are quoted, quotes doubled).
// Rows end with LF.
#pragma once

#include <string>
#include <string_view>
#include <vector>

namespace dpdf_demo::csv {

inline std::string field(std::string_view s) {
  const bool quote = s.find_first_of(",\"\r\n") != std::string_view::npos;
  if (!quote) return std::string(s);
  std::string out = "\"";
  for (const char c : s) {
    if (c == '"') out += '"';
    out += c;
  }
  out += '"';
  return out;
}

inline std::string row(const std::vector<std::string>& fields) {
  std::string out;
  for (std::size_t i = 0; i < fields.size(); ++i) {
    if (i) out += ',';
    out += field(fields[i]);
  }
  out += '\n';
  return out;
}

}  // namespace dpdf_demo::csv
