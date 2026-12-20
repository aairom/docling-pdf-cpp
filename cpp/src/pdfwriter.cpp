#include "dpdf/pdfwriter.hpp"

#include <cmath>
#include <cstdio>
#include <stdexcept>

namespace dpdf_demo::pdfwriter {

std::string fmt(double v) {
  char buf[64];
  std::snprintf(buf, sizeof buf, "%.2f", v);
  std::string s = buf;
  if (s == "-0.00") s = "0.00";
  return s;
}

std::size_t Builder::add_page(double width, double height) {
  if (!(width > 0) || !(height > 0)) throw std::invalid_argument("page size must be positive");
  pages_.push_back(Page{width, height, {}});
  return pages_.size() - 1;
}

void Builder::text(std::size_t page, std::string_view s, double x, double y, double size) {
  pages_.at(page).content += "BT /F1 " + fmt(size) + " Tf " + fmt(x) + " " + fmt(y) + " Td (" +
                             escape_literal(s) + ") Tj ET\n";
}

void Builder::line(std::size_t page, double x0, double y0, double x1, double y1, double width) {
  pages_.at(page).content += fmt(width) + " w " + fmt(x0) + " " + fmt(y0) + " m " + fmt(x1) + " " + fmt(y1) +
                             " l S\n";
}

std::string Builder::build() const {
  if (pages_.empty()) throw std::logic_error("a PDF needs at least one page");
  // Object numbers: 1 catalog, 2 page tree, 3 font, then (page, content) pairs.
  std::vector<std::string> objects;
  objects.push_back("<< /Type /Catalog /Pages 2 0 R >>");
  std::string kids;
  for (std::size_t i = 0; i < pages_.size(); ++i) kids += std::to_string(4 + 2 * i) + " 0 R ";
  objects.push_back("<< /Type /Pages /Kids [" + kids + "] /Count " + std::to_string(pages_.size()) + " >>");
  objects.push_back("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>");
  for (std::size_t i = 0; i < pages_.size(); ++i) {
    const Page& p = pages_[i];
    objects.push_back("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 " + fmt(p.width) + " " + fmt(p.height) +
                      "] /Resources << /Font << /F1 3 0 R >> >> /Contents " + std::to_string(5 + 2 * i) + " 0 R >>");
    objects.push_back("<< /Length " + std::to_string(p.content.size()) + " >>\nstream\n" + p.content + "endstream");
  }

  std::string out = "%PDF-1.4\n";
  std::vector<std::size_t> offsets;
  for (std::size_t i = 0; i < objects.size(); ++i) {
    offsets.push_back(out.size());
    out += std::to_string(i + 1) + " 0 obj\n" + objects[i] + "\nendobj\n";
  }
  const std::size_t xref = out.size();
  out += "xref\n0 " + std::to_string(objects.size() + 1) + "\n0000000000 65535 f \n";
  for (const std::size_t off : offsets) {
    char buf[32];
    std::snprintf(buf, sizeof buf, "%010zu 00000 n \n", off);
    out += buf;
  }
  out += "trailer\n<< /Size " + std::to_string(objects.size() + 1) + " /Root 1 0 R >>\nstartxref\n" +
         std::to_string(xref) + "\n%%EOF\n";
  return out;
}

}  // namespace dpdf_demo::pdfwriter
