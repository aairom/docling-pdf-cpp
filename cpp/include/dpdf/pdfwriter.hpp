// A tiny, deterministic PDF writer for the ruled-table fixture. PdfEditor has no line drawing call, and the
// demo needs stroked lines, so this writer produces pages with built-in Helvetica text and stroked segments.
#pragma once

#include <string>
#include <string_view>
#include <vector>

namespace dpdf_demo::pdfwriter {

// Escapes a string for a PDF literal string: backslash and parentheses.
inline std::string escape_literal(std::string_view s) {
  std::string out;
  for (const char c : s) {
    if (c == '\\' || c == '(' || c == ')') out += '\\';
    out += c;
  }
  return out;
}

// Fixed 2-decimal numbers keep the output identical in every locale and in the Rust twin.
std::string fmt(double v);

class Builder {
 public:
  // Starts a page of the given size in points and returns its index.
  std::size_t add_page(double width, double height);
  // Helvetica text with its baseline start at (x, y).
  void text(std::size_t page, std::string_view s, double x, double y, double size);
  // A stroked line segment.
  void line(std::size_t page, double x0, double y0, double x1, double y1, double width = 1.0);
  // The whole file: header, objects, cross-reference table and trailer.
  std::string build() const;
  std::size_t page_count() const { return pages_.size(); }

 private:
  struct Page {
    double width, height;
    std::string content;
  };
  std::vector<Page> pages_;
};

}  // namespace dpdf_demo::pdfwriter
