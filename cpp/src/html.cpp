#include "dpdf/html.hpp"

#include <sstream>

#include "dpdf/json.hpp"
#include "dpdf/png.hpp"

namespace dpdf_demo::html {

std::string escape(std::string_view s) {
  std::string out;
  out.reserve(s.size());
  for (const char c : s) {
    switch (c) {
      case '&': out += "&amp;"; break;
      case '<': out += "&lt;"; break;
      case '>': out += "&gt;"; break;
      case '"': out += "&quot;"; break;
      case '\'': out += "&#39;"; break;
      default: out += c;
    }
  }
  return out;
}

namespace {

const char* kStyle = R"CSS(
body{font-family:-apple-system,Helvetica,Arial,sans-serif;font-size:20px;margin:0;background:#f4f4f4;color:#161616}
header{background:#161616;color:#fff;padding:16px 24px}
header h1{margin:0;font-size:25px;font-weight:600}header p{margin:4px 0 0;color:#c6c6c6;font-size:16px}
main{padding:16px 24px;max-width:1200px;margin:0 auto}
section.doc{background:#fff;margin:16px 0;padding:16px 20px;border-left:4px solid #0f62fe}
h2{margin:0 0 8px;font-size:22.5px}h3{margin:16px 0 6px;font-size:19px}
table{border-collapse:collapse;font-size:15px;margin:6px 0;display:block;max-width:100%;overflow-x:auto}
th,td{border:1px solid #c6c6c6;padding:3px 8px;text-align:left;vertical-align:top}
th{background:#e0e0e0}td.n{text-align:right;font-variant-numeric:tabular-nums}
.note{font-size:15px;color:#525252}.err{color:#a2191f;font-weight:600}
.badge{display:inline-block;background:#d0e2ff;color:#001d6c;padding:1px 8px;border-radius:10px;font-size:14px}
.page{border-top:1px solid #e0e0e0;margin-top:16px;padding-top:8px}
.controls label{margin-right:14px;font-size:15px}.controls{margin:6px 0}
.stage{position:relative;display:block;max-width:100%;box-sizing:border-box;border:1px solid #8d8d8d;background:#fff;line-height:0}
.stage img,.stage svg{display:block}.stage img{max-width:100%;height:auto}.stage svg{position:absolute;left:0;top:0;width:100%;height:100%}
.words rect{fill:rgba(15,98,254,.12);stroke:#0f62fe;stroke-width:.4}
.lines rect{fill:none;stroke:#198038;stroke-width:.8}
.shapes rect{fill:none;stroke:#da1e28;stroke-width:.8}
.images rect{fill:rgba(255,131,43,.2);stroke:#ff832b;stroke-width:1}
.tables rect{fill:none;stroke:#8a3ffc;stroke-width:1.6}
.toggle-words:not(:checked)~.stage .words,.toggle-lines:not(:checked)~.stage .lines,
.toggle-shapes:not(:checked)~.stage .shapes,.toggle-images:not(:checked)~.stage .images,
.toggle-tables:not(:checked)~.stage .tables{display:none}
pre{background:#f4f4f4;padding:8px;overflow:auto;font-size:15px;max-height:240px}
)CSS";

void rect(std::ostringstream& o, const Box& b) {
  o << "<rect x=\"" << json::number(b.x0) << "\" y=\"" << json::number(b.y0) << "\" width=\""
    << json::number(b.width()) << "\" height=\"" << json::number(b.height()) << "\"/>";
}

void table_head(std::ostringstream& o, std::initializer_list<const char*> heads) {
  o << "<table><tr>";
  for (const char* h : heads) o << "<th>" << h << "</th>";
  o << "</tr>";
}

void page_section(std::ostringstream& o, const DocData& doc, std::size_t di, const PageData& p) {
  o << "<div class=\"page\"><h3>Page " << p.number << "</h3>";
  if (!p.ok) {
    o << "<p class=\"err\">This page failed: " << escape(p.error) << "</p></div>";
    return;
  }
  o << "<p class=\"note\">" << json::number(p.width) << " x " << json::number(p.height) << " pt, rotation "
    << p.rotation << ", " << p.char_count << " characters, " << p.words.size() << " words, " << p.lines.size()
    << " lines, " << p.shapes.size() << " shapes, " << p.images.size() << " images, "
    << p.structure.tables.size() << " detected table(s)</p>";

  const std::string id = "d" + std::to_string(di) + "p" + std::to_string(p.number);
  o << "<div class=\"controls\">";
  for (const char* k : {"words", "lines", "shapes", "images", "tables"}) {
    o << "<input type=\"checkbox\" class=\"toggle-" << k << "\" id=\"" << id << "-" << k << "\"";
    if (std::string_view(k) == "words" || std::string_view(k) == "tables") o << " checked";
    o << "> <label for=\"" << id << "-" << k << "\">" << k << "</label>";
  }
  o << "<div class=\"stage\" style=\"width:" << json::number(p.width) << "px\">";
  if (!p.png.empty()) {
    o << "<img alt=\"Render of page " << p.number << " of " << escape(doc.file) << "\" src=\"data:image/png;base64,"
      << png::base64(p.png) << "\" width=\"" << json::number(p.width) << "\" height=\"" << json::number(p.height)
      << "\">";
  } else {
    o << "<div style=\"width:" << json::number(p.width) << "px;height:" << json::number(p.height) << "px\"></div>";
  }
  // The SVG uses PDF points with the y axis flipped, so boxes can be drawn with their PDF coordinates.
  o << "<svg viewBox=\"0 0 " << json::number(p.width) << " " << json::number(p.height)
    << "\" xmlns=\"http://www.w3.org/2000/svg\"><g transform=\"translate(0," << json::number(p.height)
    << ") scale(1,-1)\">";
  o << "<g class=\"words\">";
  for (const Cell& c : p.words) rect(o, c.box);
  o << "</g><g class=\"lines\">";
  for (const Cell& c : p.lines) rect(o, c.box);
  o << "</g><g class=\"shapes\">";
  for (const Shape& s : p.shapes) rect(o, s.box);
  o << "</g><g class=\"images\">";
  for (const ImageItem& im : p.images) rect(o, im.box);
  o << "</g><g class=\"tables\">";
  for (const Table& t : p.structure.tables) rect(o, t.box);
  o << "</g></g></svg></div></div>";

  o << "<h3>Text</h3><pre>" << escape(p.text) << "</pre>";

  if (!p.structure.tables.empty()) {
    o << "<h3>Detected tables <span class=\"badge\">demo post-processing</span></h3>"
      << "<p class=\"note\">Found from stroked shape lines and word cells by this demo, not by docling-pdf.</p>";
    for (const Table& t : p.structure.tables) {
      o << "<table>";
      for (const auto& row : t.cells) {
        o << "<tr>";
        for (const std::string& cell : row) o << "<td>" << escape(cell) << "</td>";
        o << "</tr>";
      }
      o << "</table>";
    }
  }
  if (!p.structure.blocks.empty()) {
    o << "<h3>Reading order <span class=\"badge\">demo post-processing</span></h3><ol>";
    for (const Block& b : p.structure.blocks) o << "<li><pre>" << escape(b.text()) << "</pre></li>";
    o << "</ol>";
  }

  if (!p.shapes.empty()) {
    o << "<h3>Shapes</h3>";
    table_head(o, {"#", "x0", "y0", "x1", "y1", "line width"});
    std::size_t i = 0;
    for (const Shape& s : p.shapes) {
      o << "<tr><td class=\"n\">" << ++i << "</td><td class=\"n\">" << json::number(s.box.x0) << "</td><td class=\"n\">"
        << json::number(s.box.y0) << "</td><td class=\"n\">" << json::number(s.box.x1) << "</td><td class=\"n\">"
        << json::number(s.box.y1) << "</td><td class=\"n\">" << json::number(s.line_width) << "</td></tr>";
    }
    o << "</table>";
  }
  if (!p.images.empty()) {
    o << "<h3>Images</h3>";
    table_head(o, {"#", "x0", "y0", "x1", "y1", "pixels", "visible"});
    std::size_t i = 0;
    for (const ImageItem& im : p.images) {
      o << "<tr><td class=\"n\">" << ++i << "</td><td class=\"n\">" << json::number(im.box.x0) << "</td><td class=\"n\">"
        << json::number(im.box.y0) << "</td><td class=\"n\">" << json::number(im.box.x1) << "</td><td class=\"n\">"
        << json::number(im.box.y1) << "</td><td>" << im.width << " x " << im.height << "</td><td>"
        << (im.visible ? "yes" : "no") << "</td></tr>";
    }
    o << "</table>";
  }
  o << "<h3>Words</h3>";
  table_head(o, {"text", "x0", "y0", "x1", "y1"});
  for (const Cell& c : p.words) {
    o << "<tr><td>" << escape(c.text) << "</td><td class=\"n\">" << json::number(c.box.x0) << "</td><td class=\"n\">"
      << json::number(c.box.y0) << "</td><td class=\"n\">" << json::number(c.box.x1) << "</td><td class=\"n\">"
      << json::number(c.box.y1) << "</td></tr>";
  }
  o << "</table>";
  if (!p.timings.empty()) {
    o << "<h3>Timings</h3>";
    table_head(o, {"step", "seconds"});
    for (const Timing& t : p.timings) {
      o << "<tr><td>" << escape(t.step) << "</td><td class=\"n\">" << json::number(t.seconds) << "</td></tr>";
    }
    o << "</table>";
  }
  o << "</div>";
}

}  // namespace

std::string report(const std::vector<DocData>& docs, std::string_view generated) {
  std::ostringstream o;
  o << "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\">"
    << "<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">"
    << "<title>docling-pdf demo report</title><style>" << kStyle << "</style></head><body>"
    << "<header><h1>docling-pdf demo report</h1><p>C++ demo, generated " << escape(generated) << ". "
    << docs.size() << " document(s).</p></header><main>";
  std::size_t di = 0;
  for (const DocData& d : docs) {
    o << "<section class=\"doc\"><h2>" << escape(d.file) << "</h2>";
    if (!d.error.empty()) {
      o << "<p class=\"err\">Could not load this document: " << escape(d.error) << "</p></section>";
      ++di;
      continue;
    }
    o << "<p class=\"note\">docling-pdf " << escape(d.library_version) << ", PDF " << escape(d.pdf_version) << ", "
      << d.page_count << " page(s)</p>";
    if (!d.info.empty()) {
      table_head(o, {"key", "value"});
      for (const auto& [k, v] : d.info) o << "<tr><td>" << escape(k) << "</td><td>" << escape(v) << "</td></tr>";
      o << "</table>";
    }
    for (const PageData& p : d.pages) page_section(o, d, di, p);
    o << "</section>";
    ++di;
  }
  o << "</main></body></html>\n";
  return o.str();
}

}  // namespace dpdf_demo::html
