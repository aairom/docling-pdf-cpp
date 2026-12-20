#include "dpdf/export.hpp"

#include "dpdf/csv.hpp"
#include "dpdf/json.hpp"

namespace dpdf_demo::exporter {

namespace {
std::string num(double v) { return json::number(v); }

void write_box(json::Writer& w, const Box& b) { w.box(b.x0, b.y0, b.x1, b.y1); }

void write_cells(json::Writer& w, const std::vector<Cell>& cells) {
  w.begin_array();
  for (const Cell& c : cells) {
    w.begin_object().key("text").value(c.text).key("box");
    write_box(w, c.box);
    w.end_object();
  }
  w.end_array();
}
}  // namespace

std::string to_json(const DocData& doc, const std::string& generator) {
  json::Writer w;
  w.begin_object();
  w.key("schema_version").value(kSchemaVersion);
  w.key("generator").value(generator);
  w.key("file").value(doc.file);
  w.key("library_version").value(doc.library_version);
  if (!doc.error.empty()) {
    w.key("error").value(doc.error);
    w.end_object();
    return w.str();
  }
  w.key("pdf_version").value(doc.pdf_version);
  w.key("page_count").value(doc.page_count);
  w.key("info").begin_object();
  for (const auto& [k, v] : doc.info) w.key(k).value(v);
  w.end_object();
  w.key("pages").begin_array();
  for (const PageData& p : doc.pages) {
    w.begin_object();
    w.key("number").value(p.number);
    w.key("ok").value(p.ok);
    if (!p.ok) {
      w.key("error").value(p.error);
      w.end_object();
      continue;
    }
    w.key("width").value(p.width).key("height").value(p.height).key("rotation").value(p.rotation);
    w.key("char_count").value(p.char_count);
    w.key("text").value(p.text);
    w.key("words");
    write_cells(w, p.words);
    w.key("lines");
    write_cells(w, p.lines);
    w.key("shapes").begin_array();
    for (const Shape& s : p.shapes) {
      w.begin_object().key("box");
      write_box(w, s.box);
      w.key("line_width").value(s.line_width).end_object();
    }
    w.end_array();
    w.key("images").begin_array();
    for (const ImageItem& im : p.images) {
      w.begin_object().key("box");
      write_box(w, im.box);
      w.key("width").value(im.width).key("height").value(im.height).key("visible").value(im.visible).end_object();
    }
    w.end_array();
    w.key("structure").begin_object();
    w.key("source").value("demo-postprocessing");
    w.key("blocks").begin_array();
    for (const Block& b : p.structure.blocks) {
      w.begin_object().key("box");
      write_box(w, b.box);
      w.key("text").value(b.text()).end_object();
    }
    w.end_array();
    w.key("tables").begin_array();
    for (const Table& t : p.structure.tables) {
      w.begin_object().key("box");
      write_box(w, t.box);
      w.key("rows").value(t.rows).key("cols").value(t.cols).key("cells").begin_array();
      for (const auto& row : t.cells) {
        w.begin_array();
        for (const std::string& c : row) w.value(c);
        w.end_array();
      }
      w.end_array().end_object();
    }
    w.end_array();
    w.end_object();  // structure
    w.end_object();  // page
  }
  w.end_array();
  w.end_object();
  return w.str();
}

std::string csv_cells(const DocData& doc, bool lines) {
  std::string out = csv::row({"page_number", "text", "x0", "y0", "x1", "y1"});
  for (const PageData& p : doc.pages) {
    if (!p.ok) continue;
    for (const Cell& c : lines ? p.lines : p.words) {
      out += csv::row({std::to_string(p.number), c.text, num(c.box.x0), num(c.box.y0), num(c.box.x1), num(c.box.y1)});
    }
  }
  return out;
}

std::string csv_shapes(const DocData& doc) {
  std::string out = csv::row({"page_number", "x0", "y0", "x1", "y1", "line_width"});
  for (const PageData& p : doc.pages) {
    if (!p.ok) continue;
    for (const Shape& s : p.shapes) {
      out += csv::row({std::to_string(p.number), num(s.box.x0), num(s.box.y0), num(s.box.x1), num(s.box.y1),
                       num(s.line_width)});
    }
  }
  return out;
}

std::string csv_images(const DocData& doc) {
  std::string out = csv::row({"page_number", "x0", "y0", "x1", "y1", "width", "height", "visible"});
  for (const PageData& p : doc.pages) {
    if (!p.ok) continue;
    for (const ImageItem& im : p.images) {
      out += csv::row({std::to_string(p.number), num(im.box.x0), num(im.box.y0), num(im.box.x1), num(im.box.y1),
                       std::to_string(im.width), std::to_string(im.height), im.visible ? "true" : "false"});
    }
  }
  return out;
}

std::string csv_tables(const DocData& doc) {
  std::string out = csv::row({"page_number", "table", "row", "col", "text"});
  for (const PageData& p : doc.pages) {
    if (!p.ok) continue;
    int ti = 0;
    for (const Table& t : p.structure.tables) {
      for (int r = 0; r < t.rows; ++r) {
        for (int c = 0; c < t.cols; ++c) {
          out += csv::row({std::to_string(p.number), std::to_string(ti), std::to_string(r), std::to_string(c),
                           t.cells[static_cast<std::size_t>(r)][static_cast<std::size_t>(c)]});
        }
      }
      ++ti;
    }
  }
  return out;
}

}  // namespace dpdf_demo::exporter
