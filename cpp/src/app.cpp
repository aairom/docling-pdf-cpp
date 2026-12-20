#include "dpdf/app.hpp"

#include <docling_pdf.hpp>

#include <algorithm>
#include <iostream>
#include <map>
#include <optional>
#include <sstream>

#include "dpdf/csv.hpp"
#include "dpdf/export.hpp"
#include "dpdf/fixture_content.hpp"
#include "dpdf/html.hpp"
#include "dpdf/json.hpp"
#include "dpdf/png.hpp"
#include "dpdf/structure.hpp"

namespace dp = docling_pdf;
namespace fs = std::filesystem;

namespace dpdf_demo {

namespace {

constexpr const char* kGenerator = "dpdf-demo-cpp";

// ---- extraction helpers ------------------------------------------------------------------------------------

std::vector<Cell> read_cells(const dp::Page& page, dp::CellKind kind) {
  const dp::CellTable table = page.cells(kind);
  std::vector<Cell> out;
  const std::size_t n = table.size();
  if (n == 0) return out;
  // Keep every column alive while its string_view rows are used.
  const dp::TextColumn text = table.text();
  const dp::Column<double> x0 = table.x0(), y0 = table.y0(), x1 = table.x1(), y1 = table.y1();
  out.reserve(n);
  for (std::size_t i = 0; i < n; ++i) {
    const auto k = static_cast<std::int64_t>(i);
    out.push_back(Cell{std::string(text[k]), Box{x0[k], y0[k], x1[k], y1[k]}});
  }
  return out;
}

std::vector<Box> read_boxes(const dp::BoxTable& table) {
  std::vector<Box> out;
  const std::size_t n = table.size();
  if (n == 0) return out;
  const dp::Column<double> x0 = table.x0(), y0 = table.y0(), x1 = table.x1(), y1 = table.y1();
  for (std::size_t i = 0; i < n; ++i) {
    const auto k = static_cast<std::int64_t>(i);
    out.push_back(Box{x0[k], y0[k], x1[k], y1[k]});
  }
  return out;
}

PageData read_page(const dp::Page& page, const ExtractOptions& options) {
  PageData p;
  p.number = page.number();
  const dp::Geometry g = page.geometry();
  p.width = g.width;
  p.height = g.height;
  p.rotation = g.rotation;
  p.char_count = page.cells(dp::CellKind::char_cells).size();
  p.text = page.text(dp::TextMode::plain);
  p.words = read_cells(page, dp::CellKind::word_cells);
  p.lines = read_cells(page, dp::CellKind::line_cells);

  const dp::ShapeTable shapes = page.shapes();
  if (const std::size_t n = shapes.size(); n > 0) {
    const dp::Column<double> x0 = shapes.x0(), y0 = shapes.y0(), x1 = shapes.x1(), y1 = shapes.y1();
    const dp::Column<double> lw = shapes.line_width();
    for (std::size_t i = 0; i < n; ++i) {
      const auto k = static_cast<std::int64_t>(i);
      Shape s;
      s.box = Box{x0[k], y0[k], x1[k], y1[k]};
      s.line_width = lw[k];
      p.shapes.push_back(s);
    }
  }

  const dp::ImageTable images = page.images();
  if (const std::size_t n = images.size(); n > 0) {
    const dp::Column<double> x0 = images.x0(), y0 = images.y0(), x1 = images.x1(), y1 = images.y1();
    const dp::Column<std::int32_t> w = images.image_width(), h = images.image_height();
    const dp::Column<std::uint8_t> vis = images.is_visible();
    for (std::size_t i = 0; i < n; ++i) {
      const auto k = static_cast<std::int64_t>(i);
      ImageItem im;
      im.box = Box{x0[k], y0[k], x1[k], y1[k]};
      im.width = w[k];
      im.height = h[k];
      im.visible = vis[k] != 0;
      p.images.push_back(im);
    }
  }

  // Stroked axis-aligned segments: the input of the ruled-table detection.
  p.horizontal_lines = read_boxes(page.shape_lines({.horizontal = true, .vertical = false, .tolerance = 0.5}));
  p.vertical_lines = read_boxes(page.shape_lines({.horizontal = false, .vertical = true, .tolerance = 0.5}));

  if (options.timings) {
    const dp::TimingTable timings = page.timings();
    if (const std::size_t n = timings.size(); n > 0) {
      const dp::TextColumn step = timings.step();
      const dp::Column<double> seconds = timings.seconds();
      for (std::size_t i = 0; i < n; ++i) {
        const auto k = static_cast<std::int64_t>(i);
        p.timings.push_back(Timing{std::string(step[k]), seconds[k]});
      }
    }
  }

  p.structure = structure::analyze(p.lines, p.words, p.horizontal_lines, p.vertical_lines);

  if (options.render) {
    try {
      const dp::Image image = page.render(options.scale);
      const dp::Column<std::uint8_t> pixels = image.pixels();
      p.png = png::encode_rgb(image.width(), image.height(), pixels.as_span().data(),
                              static_cast<std::size_t>(image.stride()));
    } catch (const std::exception&) {
      p.png.clear();  // a page that cannot be rendered is still reported
    }
  }
  return p;
}

void read_document_info(dp::Parser& parser, dp::DocumentId id, DocData& doc) {
  const dp::DocumentInfo info = parser.document_info(id);
  doc.pdf_version = info.pdf_version();
  const dp::InfoTable table = info.info();
  if (const std::size_t n = table.size(); n > 0) {
    const dp::TextColumn key = table.key();
    const dp::TextColumn value = table.value();
    for (std::size_t i = 0; i < n; ++i) {
      const auto k = static_cast<std::int64_t>(i);
      doc.info.emplace_back(std::string(key[k]), std::string(value[k]));
    }
  }
  std::sort(doc.info.begin(), doc.info.end());
}

std::string describe(const dp::Error& e) { return std::string(e.what()); }

}  // namespace

std::vector<DocData> extract_documents(const std::vector<fs::path>& pdfs, const ExtractOptions& options) {
  std::vector<DocData> docs(pdfs.size());
  std::map<std::uint64_t, std::size_t> by_id;
  std::vector<dp::PageRequest> requests;

  dp::Parser parser({.threads = std::max(1, options.threads)});
  for (std::size_t i = 0; i < pdfs.size(); ++i) {
    DocData& doc = docs[i];
    doc.file = pdfs[i].filename().string();
    doc.library_version = std::string(dp::version());
    try {
      const dp::DocumentId id = parser.load(dp::Source::from_file(pdfs[i].string()));
      doc.page_count = parser.page_count(id);
      read_document_info(parser, id, doc);
      by_id[static_cast<std::uint64_t>(id)] = i;
      dp::DecodeOptions decode;
      decode.renderable = options.render;
      requests.push_back(dp::PageRequest::all(id, decode));
    } catch (const dp::Error& e) {
      doc.error = describe(e);
    }
  }
  if (requests.empty()) return docs;

  for (const dp::PageResult& result : parser.run(requests)) {
    const auto it = by_id.find(static_cast<std::uint64_t>(result.document()));
    if (it == by_id.end()) continue;
    PageData page;
    if (result) {
      try {
        page = read_page(result.page(), options);
      } catch (const dp::Error& e) {
        page.ok = false;
        page.error = describe(e);
      }
    } else {
      page.ok = false;
      page.error = describe(*result.error());
    }
    page.number = result.page_number();
    docs[it->second].pages.push_back(std::move(page));
  }
  for (DocData& d : docs) {
    std::sort(d.pages.begin(), d.pages.end(), [](const PageData& a, const PageData& b) { return a.number < b.number; });
  }
  return docs;
}

DocData extract_document(const fs::path& pdf, const ExtractOptions& options) {
  return extract_documents({pdf}, options).front();
}

// ---- fixtures ---------------------------------------------------------------------------------------------

std::vector<fs::path> generate_fixtures(const fs::path& dir, const std::string& ts) {
  fs::create_directories(dir);
  std::vector<fs::path> out;

  // 1. Multi-page text document with metadata, an outline and a link (all PdfEditor calls).
  {
    dp::PdfEditor editor;
    for (const auto& tp : fixture::kTextPages) {
      editor.insert_blank_page(editor.page_count() + 1, fixture::kPageWidth, fixture::kPageHeight);
      const int no = editor.page_count();
      editor.draw_text(no, tp.title, 72, 720, 20, dp::StandardFont::helvetica_bold);
      double y = 680;
      for (const char* line : tp.lines) {
        editor.draw_text(no, line, 72, y, 12);
        y -= 20;
      }
    }
    std::map<std::string, std::optional<std::string>> meta;
    for (const auto& [k, v] : fixture::kMetadata) meta[k] = v;
    editor.add_metadata(meta);
    for (int i = 0; i < static_cast<int>(fixture::kTextPages.size()); ++i) {
      dp::OutlineItem item;
      item.title = fixture::kTextPages[static_cast<std::size_t>(i)].title;
      item.page_no = i + 1;
      editor.add_outline_item(item);
    }
    editor.add_link(1, dp::Rect{72, 660, 300, 680}, 2);
    const fs::path path = dir / (ts + "_text_document.pdf");
    editor.write_to_path(path.string());
    out.push_back(path);
  }

  // 2. The ruled table (raw PDF writer: PdfEditor cannot draw lines).
  {
    const fs::path path = dir / (ts + "_ruled_table.pdf");
    util::write_file(path, fixture::ruled_table_pdf());
    out.push_back(path);
  }

  // 3. An edited document: two pages, the second rotated by 90 degrees.
  {
    dp::PdfEditor editor;
    for (int i = 0; i < 2; ++i) {
      editor.insert_blank_page(editor.page_count() + 1, fixture::kPageWidth, fixture::kPageHeight);
      editor.draw_text(i + 1, i == 0 ? "Edited document: page 1" : "Edited document: page 2 (rotated)", 72, 700, 16);
    }
    editor.rotate_page(2, 90);
    editor.add_metadata({{"Title", std::string("Edited fixture")}, {"Producer", std::string("dpdf-demo")}});
    const fs::path path = dir / (ts + "_edited_document.pdf");
    editor.write_to_path(path.string());
    out.push_back(path);
  }
  return out;
}

std::string edit_document(const fs::path& source, const fs::path& out) {
  {
    dp::PdfEditor editor(dp::Source::from_file(source.string()));
    editor.rotate_page(1, 90);
    editor.draw_text(1, "Edited by dpdf-demo", 72, 40, 12);
    editor.add_metadata({{"Producer", std::string("dpdf-demo edit")}});
    editor.write_to_path(out.string());
  }
  // Prove the edits by parsing the result again.
  ExtractOptions opts;
  opts.render = false;
  const DocData doc = extract_document(out, opts);
  if (!doc.error.empty()) throw dp::IoError("edited file cannot be read: " + doc.error);
  const PageData& first = doc.pages.at(0);
  std::string producer;
  for (const auto& [k, v] : doc.info) {
    if (k == "Producer") producer = v;
  }
  std::ostringstream s;
  s << "pages: " << doc.page_count << "\n"
    << "page 1 rotation: " << first.rotation << "\n"
    << "stamp found: " << (first.text.find("Edited by dpdf-demo") != std::string::npos ? "yes" : "no") << "\n"
    << "producer: " << producer << "\n";
  return s.str();
}

// ---- CLI ---------------------------------------------------------------------------------------------------

namespace {

const char* kUsage = R"(dpdf-demo (C++): a demonstration of docling-pdf

Usage: dpdf-demo <command> [pdf] [options]

Commands:
  version                 print the demo and library versions
  generate                write the three fixture PDFs
  info <pdf>              document info as JSON
  text <pdf>              plain text of every page
  cells <pdf>             word cells as CSV (--kind words|lines, --format csv|json)
  shapes <pdf>            shapes as CSV
  images <pdf>            images as CSV
  render <pdf>            one PNG per page
  edit <pdf>              rotate page 1, stamp text, write and verify
  structure <pdf>         reading order and ruled tables as JSON (demo post-processing)
  report <pdf>            JSON report file (--html also writes the HTML report)
  batch                   JSON report of every PDF found below the input folder
  demo                    everything: JSON, CSV, PNG and HTML for every PDF (fixtures if input is empty)

Options:
  --input <dir>           input folder (default: input)
  --out <dir>             output folder (default: output)
  --scale <n>             render scale, 1 = 72 ppi (default: 1)
  --threads <n>           worker threads (default: 4, env DPDF_THREADS)
  --timestamp <ts>        fixed timestamp for output names (default: now)
  --html                  also write the HTML report (report command)
)";

struct Context {
  fs::path input_dir, out_dir;
  std::string ts;
  ExtractOptions extract;
  std::ostream& out;
  std::ostream& err;
};

int usage_error(Context& c, const std::string& message) {
  c.err << "error: " << message << "\n\n" << kUsage;
  return 2;
}

std::string stem_of(const fs::path& p) {
  std::string s = p.stem().string();
  // strip a leading "YYYYmmdd_HHMMSS_" so fixture names stay short
  if (s.size() > 16 && s[8] == '_' && s[15] == '_' && std::all_of(s.begin(), s.begin() + 8, ::isdigit)) s = s.substr(16);
  return s;
}

fs::path write_text(Context& c, const std::string& name, const std::string& ext, const std::string& data) {
  const fs::path p = util::output_path(c.out_dir, c.ts, name, ext);
  util::write_file(p, data);
  c.out << "wrote " << p.string() << "\n";
  return p;
}

std::vector<fs::path> pdfs_from(Context& c, const util::Args& a) {
  if (!a.positional.empty()) return {fs::path(a.positional.front())};
  return util::discover_pdfs(c.input_dir);
}

int fail(Context& c, const dp::Error& e) {
  c.err << "error: " << e.what() << "\n";
  return e.category() == dp::ErrorCategory::password ? 3 : 1;
}

// Writes JSON, CSV, PNG for one document. Returns nothing: the paths are printed.
void write_document_outputs(Context& c, const DocData& doc, const std::string& stem) {
  write_text(c, stem, "json", exporter::to_json(doc, kGenerator));
  if (!doc.error.empty()) return;
  write_text(c, stem + "_words", "csv", exporter::csv_cells(doc, false));
  write_text(c, stem + "_lines", "csv", exporter::csv_cells(doc, true));
  write_text(c, stem + "_shapes", "csv", exporter::csv_shapes(doc));
  write_text(c, stem + "_images", "csv", exporter::csv_images(doc));
  write_text(c, stem + "_tables", "csv", exporter::csv_tables(doc));
  for (const PageData& p : doc.pages) {
    if (p.ok && !p.png.empty()) {
      const fs::path path = util::output_path(c.out_dir, c.ts, stem + "_page" + std::to_string(p.number), "png");
      util::write_file(path, p.png);
      c.out << "wrote " << path.string() << "\n";
    }
  }
}

int command_demo(Context& c, const util::Args& a) {
  std::vector<fs::path> pdfs = pdfs_from(c, a);
  if (pdfs.empty()) {
    c.out << "no PDF found in " << c.input_dir.string() << ": generating the demo fixtures\n";
    pdfs = generate_fixtures(c.out_dir, c.ts);
    for (const fs::path& p : pdfs) c.out << "wrote " << p.string() << "\n";
  }
  c.extract.render = true;
  const std::vector<DocData> docs = extract_documents(pdfs, c.extract);
  for (std::size_t i = 0; i < docs.size(); ++i) write_document_outputs(c, docs[i], stem_of(pdfs[i]));
  write_text(c, "report", "html", html::report(docs, c.ts));
  return std::any_of(docs.begin(), docs.end(), [](const DocData& d) { return !d.error.empty(); }) ? 1 : 0;
}

}  // namespace

int run_cli(int argc, const char* const* argv, std::ostream& out, std::ostream& err) {
  // The library logs glyph and encoding warnings to stderr; the demo reports errors itself.
  try {
    dp::set_log_level(dp::LogLevel::fatal);
  } catch (const dp::Error&) {
    // the level is process-global and may already be fixed: the demo works either way
  }
  const util::Args a = util::parse_args(argc, argv);
  Context c{fs::path(a.get("input", "input")), fs::path(a.get("out", "output")),
            a.get("timestamp", util::timestamp()), {}, out, err};
  if (a.command.empty() || a.command == "help" || a.has("help")) {
    out << kUsage;
    return a.command.empty() && !a.has("help") ? 2 : 0;
  }
  try {
    c.extract.scale = a.number("scale", 1.0);
    c.extract.threads = static_cast<int>(a.number("threads", std::stod(util::env_or("DPDF_THREADS", "4"))));
    if (c.extract.scale <= 0) return usage_error(c, "--scale must be greater than 0");
    if (c.extract.threads < 1) return usage_error(c, "--threads must be at least 1");
  } catch (const std::invalid_argument& e) {
    return usage_error(c, e.what());
  }

  try {
    const std::string& cmd = a.command;
    if (cmd == "version") {
      out << "dpdf-demo (C++) with docling-pdf " << dp::version() << "\n";
      return 0;
    }
    if (cmd == "generate") {
      for (const fs::path& p : generate_fixtures(c.out_dir, c.ts)) out << "wrote " << p.string() << "\n";
      return 0;
    }
    if (cmd == "demo") return command_demo(c, a);
    if (cmd == "batch") {
      const std::vector<fs::path> pdfs = util::discover_pdfs(c.input_dir);
      if (pdfs.empty()) return usage_error(c, "no PDF found in " + c.input_dir.string());
      c.extract.render = false;
      const std::vector<DocData> docs = extract_documents(pdfs, c.extract);
      std::string summary = "file,pages,words,lines,shapes,images,tables,error\n";
      for (std::size_t i = 0; i < docs.size(); ++i) {
        write_text(c, stem_of(pdfs[i]), "json", exporter::to_json(docs[i], kGenerator));
        std::size_t words = 0, lines = 0, shapes = 0, images = 0, tables = 0;
        for (const PageData& p : docs[i].pages) {
          words += p.words.size(), lines += p.lines.size(), shapes += p.shapes.size(), images += p.images.size();
          tables += p.structure.tables.size();
        }
        summary += csv::row({docs[i].file, std::to_string(docs[i].page_count), std::to_string(words),
                             std::to_string(lines), std::to_string(shapes), std::to_string(images),
                             std::to_string(tables), docs[i].error});
      }
      write_text(c, "batch_summary", "csv", summary);
      return 0;
    }

    // The remaining commands work on one PDF.
    if (a.positional.empty()) return usage_error(c, "command '" + cmd + "' needs a PDF path");
    const fs::path pdf = a.positional.front();

    if (cmd == "edit") {
      const fs::path target = a.has("to") ? fs::path(a.get("to")) : util::output_path(c.out_dir, c.ts, stem_of(pdf) + "_edited", "pdf");
      fs::create_directories(target.parent_path().empty() ? fs::path(".") : target.parent_path());
      out << edit_document(pdf, target);
      out << "wrote " << target.string() << "\n";
      return 0;
    }

    c.extract.render = (cmd == "render" || cmd == "report");
    const DocData doc = extract_document(pdf, c.extract);
    if (!doc.error.empty()) {
      err << "error: " << doc.error << "\n";
      return doc.error.find("assword") != std::string::npos ? 3 : 1;
    }
    if (cmd == "info") {
      json::Writer w;
      w.begin_object().key("file").value(doc.file).key("library_version").value(doc.library_version);
      w.key("pdf_version").value(doc.pdf_version).key("page_count").value(doc.page_count).key("info").begin_object();
      for (const auto& [k, v] : doc.info) w.key(k).value(v);
      w.end_object().end_object();
      out << w.str() << "\n";
    } else if (cmd == "text") {
      for (const PageData& p : doc.pages) out << (p.ok ? p.text : "[page " + std::to_string(p.number) + " failed: " + p.error + "]") << '\f';
      out << "\n";
    } else if (cmd == "cells") {
      const bool lines = a.get("kind", "words") == "lines";
      if (a.get("format", "csv") == "json") {
        json::Writer w;
        w.begin_array();
        for (const PageData& p : doc.pages) {
          for (const Cell& cell : lines ? p.lines : p.words) {
            w.begin_object().key("page_number").value(p.number).key("text").value(cell.text).key("box");
            w.box(cell.box.x0, cell.box.y0, cell.box.x1, cell.box.y1).end_object();
          }
        }
        out << w.end_array().str() << "\n";
      } else {
        out << exporter::csv_cells(doc, lines);
      }
    } else if (cmd == "shapes") {
      out << exporter::csv_shapes(doc);
    } else if (cmd == "images") {
      out << exporter::csv_images(doc);
    } else if (cmd == "structure") {
      json::Writer w;
      w.begin_object().key("source").value("demo-postprocessing").key("pages").begin_array();
      for (const PageData& p : doc.pages) {
        w.begin_object().key("number").value(p.number).key("blocks").begin_array();
        for (const Block& b : p.structure.blocks) w.value(b.text());
        w.end_array().key("tables").begin_array();
        for (const Table& t : p.structure.tables) {
          w.begin_object().key("rows").value(t.rows).key("cols").value(t.cols).key("cells").begin_array();
          for (const auto& row : t.cells) {
            w.begin_array();
            for (const std::string& cell : row) w.value(cell);
            w.end_array();
          }
          w.end_array().end_object();
        }
        w.end_array().end_object();
      }
      out << w.end_array().end_object().str() << "\n";
    } else if (cmd == "render") {
      for (const PageData& p : doc.pages) {
        if (p.png.empty()) {
          err << "page " << p.number << ": not rendered\n";
          continue;
        }
        const fs::path path = util::output_path(c.out_dir, c.ts, stem_of(pdf) + "_page" + std::to_string(p.number), "png");
        util::write_file(path, p.png);
        out << "wrote " << path.string() << "\n";
      }
    } else if (cmd == "report") {
      write_text(c, stem_of(pdf), "json", exporter::to_json(doc, kGenerator));
      if (a.has("html")) write_text(c, stem_of(pdf) + "_report", "html", html::report({doc}, c.ts));
    } else {
      return usage_error(c, "unknown command '" + cmd + "'");
    }
    return 0;
  } catch (const dp::Error& e) {
    return fail(c, e);
  } catch (const std::exception& e) {
    err << "error: " << e.what() << "\n";
    return 1;
  }
}

}  // namespace dpdf_demo
