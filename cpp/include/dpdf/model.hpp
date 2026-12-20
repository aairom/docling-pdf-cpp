// Plain data model shared by every part of the demo. It deliberately contains no docling-pdf types, so the
// writers, the post-processing and the HTML report can be unit tested without the library or a PDF.
#pragma once

#include <cstdint>
#include <string>
#include <utility>
#include <vector>

namespace dpdf_demo {

// A box in PDF points: (x0, y0) is the bottom-left corner, (x1, y1) the top-right corner (y grows upwards).
struct Box {
  double x0 = 0, y0 = 0, x1 = 0, y1 = 0;
  double width() const { return x1 - x0; }
  double height() const { return y1 - y0; }
  double cx() const { return (x0 + x1) / 2; }
  double cy() const { return (y0 + y1) / 2; }
  bool contains(double x, double y) const { return x >= x0 && x <= x1 && y >= y0 && y <= y1; }
};

// A word or a text line cell.
struct Cell {
  std::string text;
  Box box;
};

struct Shape {
  Box box;
  double line_width = 0;
  int stroke[3] = {0, 0, 0};
};

struct ImageItem {
  Box box;
  int width = 0, height = 0;
  bool visible = true;
};

struct Timing {
  std::string step;
  double seconds = 0;
};

// A group of text lines that belong together (demo post-processing).
struct Block {
  Box box;
  std::vector<std::string> lines;
  std::string text() const {
    std::string out;
    for (std::size_t i = 0; i < lines.size(); ++i) {
      if (i) out += '\n';
      out += lines[i];
    }
    return out;
  }
};

// A ruled table found from stroked lines (demo post-processing).
struct Table {
  Box box;
  int rows = 0, cols = 0;
  std::vector<std::vector<std::string>> cells;  // cells[row][col], rows from the top
};

struct Structure {
  std::vector<Block> blocks;  // in reading order
  std::vector<Table> tables;
};

struct PageData {
  int number = 0;
  bool ok = true;
  std::string error;  // set when !ok
  double width = 0, height = 0;
  int rotation = 0;
  std::size_t char_count = 0;
  std::string text;
  std::vector<Cell> words, lines;
  std::vector<Shape> shapes;
  std::vector<ImageItem> images;
  std::vector<Box> horizontal_lines, vertical_lines;  // stroked axis-aligned segments (Page::shape_lines)
  std::vector<Timing> timings;
  Structure structure;
  std::vector<std::uint8_t> png;  // the rendered page, empty when not rendered
};

struct DocData {
  std::string file;  // file name only
  std::string library_version;
  std::string pdf_version;
  int page_count = 0;
  std::string error;  // set when the document could not be loaded
  std::vector<std::pair<std::string, std::string>> info;  // the /Info dictionary, sorted by key
  std::vector<PageData> pages;                            // sorted by page number
};

}  // namespace dpdf_demo
