#include "dpdf/fixture_content.hpp"

#include "dpdf/pdfwriter.hpp"

namespace dpdf_demo::fixture {

std::string ruled_table_pdf() {
  pdfwriter::Builder b;
  const std::size_t page = b.add_page(kPageWidth, kPageHeight);
  b.text(page, "Inventory", 72, 740, 18);
  b.text(page, "Stock levels by product.", 72, 712, 11);

  // Grid: 3 columns x 4 rows, 150 x 30 points per cell, top edge at y = 680.
  const double x0 = 72, col_w = 150, top = 680, row_h = 30;
  const int cols = 3, rows = 4;
  for (int r = 0; r <= rows; ++r) {
    const double y = top - r * row_h;
    b.line(page, x0, y, x0 + cols * col_w, y);
  }
  for (int c = 0; c <= cols; ++c) {
    const double x = x0 + c * col_w;
    b.line(page, x, top, x, top - rows * row_h);
  }
  for (int r = 0; r < rows; ++r) {
    for (int c = 0; c < cols; ++c) {
      b.text(page, kTableRows[static_cast<std::size_t>(r)][static_cast<std::size_t>(c)], x0 + c * col_w + 6,
             top - r * row_h - 20, 11);
    }
  }
  b.text(page, "Prices in EUR.", 72, 530, 11);
  return b.build();
}

}  // namespace dpdf_demo::fixture
