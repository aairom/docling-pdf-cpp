// Tests that need the installed docling-pdf: fixture generation, extraction, structure detection on a real
// ruled table, editing and the CLI. They write below ./test-work (the build folder is the working directory).
#include <filesystem>
#include <sstream>

#include "dpdf/app.hpp"
#include "dpdf/fixture_content.hpp"
#include "dpdf/util.hpp"
#include "harness.hpp"

namespace fs = std::filesystem;
using namespace dpdf_demo;

namespace {

// A fresh, empty work folder per call.
fs::path work_dir(const std::string& name) {
  const fs::path dir = fs::path("test-work") / name;
  fs::remove_all(dir);
  fs::create_directories(dir);
  return dir;
}

// The generated fixtures, made once and shared by the tests.
const std::vector<fs::path>& fixtures() {
  static const std::vector<fs::path> paths = generate_fixtures(work_dir("fixtures"), "t");
  return paths;
}

ExtractOptions no_render() {
  ExtractOptions o;
  o.render = false;
  o.threads = 2;
  return o;
}

int run(const std::vector<std::string>& args, std::string* out = nullptr, std::string* err = nullptr) {
  std::vector<const char*> argv{"dpdf-demo"};
  for (const std::string& a : args) argv.push_back(a.c_str());
  std::ostringstream o, e;
  const int code = run_cli(static_cast<int>(argv.size()), argv.data(), o, e);
  if (out) *out = o.str();
  if (err) *err = e.str();
  return code;
}

bool contains(const std::string& s, const std::string& part) { return s.find(part) != std::string::npos; }

}  // namespace

TEST("generate_fixtures writes three PDFs") {
  const auto& paths = fixtures();
  CHECK_EQ(paths.size(), static_cast<std::size_t>(3));
  for (const fs::path& p : paths) {
    CHECK(fs::exists(p));
    CHECK(fs::file_size(p) > 100);
  }
}

TEST("text document: three pages, text and metadata") {
  const DocData doc = extract_document(fixtures()[0], no_render());
  CHECK(doc.error.empty());
  CHECK_EQ(doc.page_count, 3);
  CHECK_EQ(doc.pages.size(), static_cast<std::size_t>(3));
  CHECK(doc.pages[0].ok);
  CHECK(contains(doc.pages[0].text, "Quarterly Report"));
  CHECK(contains(doc.pages[2].text, "Conclusions"));
  CHECK_NEAR(doc.pages[0].width, 612.0, 0.01);
  CHECK_NEAR(doc.pages[0].height, 792.0, 0.01);
  CHECK(!doc.pages[0].words.empty());
  CHECK(!doc.pages[0].lines.empty());
  bool title = false;
  for (const auto& [k, v] : doc.info) {
    if (k == "Title" && v == "docling-pdf demo document") title = true;
  }
  CHECK(title);
}

TEST("text document: pages are sorted and words carry boxes") {
  const DocData doc = extract_document(fixtures()[0], no_render());
  for (std::size_t i = 0; i < doc.pages.size(); ++i) CHECK_EQ(doc.pages[i].number, static_cast<int>(i) + 1);
  for (const Cell& w : doc.pages[0].words) {
    CHECK(w.box.x1 > w.box.x0);
    CHECK(w.box.y1 > w.box.y0);
  }
}

TEST("ruled table: lines and a 4x3 table are found") {
  const DocData doc = extract_document(fixtures()[1], no_render());
  CHECK(doc.error.empty());
  CHECK_EQ(doc.page_count, 1);
  const PageData& p = doc.pages.at(0);
  CHECK(p.horizontal_lines.size() >= 5);
  CHECK(p.vertical_lines.size() >= 4);
  CHECK_EQ(p.structure.tables.size(), static_cast<std::size_t>(1));
  const Table& t = p.structure.tables.at(0);
  CHECK_EQ(t.rows, 4);
  CHECK_EQ(t.cols, 3);
  for (int r = 0; r < 4; ++r) {
    for (int c = 0; c < 3; ++c) {
      CHECK_EQ(t.cells.at(static_cast<std::size_t>(r)).at(static_cast<std::size_t>(c)),
               std::string(fixture::kTableRows[static_cast<std::size_t>(r)][static_cast<std::size_t>(c)]));
    }
  }
}

TEST("ruled table: text outside the table is kept in the blocks") {
  const DocData doc = extract_document(fixtures()[1], no_render());
  CHECK(!doc.pages.at(0).structure.blocks.empty());
}

TEST("edited document: page 2 is rotated by 90 degrees") {
  const DocData doc = extract_document(fixtures()[2], no_render());
  CHECK(doc.error.empty());
  CHECK_EQ(doc.page_count, 2);
  CHECK_EQ(doc.pages.at(0).rotation, 0);
  CHECK_EQ(doc.pages.at(1).rotation, 90);
}

TEST("rendering gives a PNG per page") {
  ExtractOptions o = no_render();
  o.render = true;
  const DocData doc = extract_document(fixtures()[0], o);
  for (const PageData& p : doc.pages) {
    CHECK(p.png.size() > 8);
    CHECK_EQ(static_cast<int>(p.png[1]), static_cast<int>('P'));  // "\x89PNG"
  }
}

TEST("a missing file gives DocData::error and no exception") {
  const DocData doc = extract_document("test-work/does-not-exist.pdf", no_render());
  CHECK(!doc.error.empty());
  CHECK(doc.pages.empty());
}

TEST("several documents share one parser") {
  const std::vector<DocData> docs = extract_documents({fixtures()[0], "test-work/missing.pdf", fixtures()[1]}, no_render());
  CHECK_EQ(docs.size(), static_cast<std::size_t>(3));
  CHECK(docs[0].error.empty());
  CHECK(!docs[1].error.empty());
  CHECK(docs[2].error.empty());
  CHECK_EQ(docs[0].pages.size(), static_cast<std::size_t>(3));
}

TEST("edit_document rotates, stamps and sets the producer") {
  const fs::path out = work_dir("edit") / "edited.pdf";
  const std::string summary = edit_document(fixtures()[0], out);
  CHECK(fs::exists(out));
  CHECK(contains(summary, "page 1 rotation: 90"));
  CHECK(contains(summary, "stamp found: yes"));
  CHECK(contains(summary, "producer: dpdf-demo edit"));
}

TEST("cli: version, usage and unknown command") {
  std::string out, err;
  CHECK_EQ(run({"version"}, &out, &err), 0);
  CHECK(contains(out, "docling-pdf"));
  CHECK_EQ(run({}, &out, &err), 2);
  CHECK_EQ(run({"nonsense", fixtures()[0].string()}, &out, &err), 2);
  CHECK_EQ(run({"info"}, &out, &err), 2);
  CHECK_EQ(run({"info", fixtures()[0].string(), "--scale", "abc"}, &out, &err), 2);
  CHECK_EQ(run({"render", fixtures()[0].string(), "--scale", "0"}, &out, &err), 2);
}

TEST("cli: info, text, cells, shapes, images and structure") {
  const std::string pdf = fixtures()[1].string();
  std::string out, err;
  CHECK_EQ(run({"info", pdf}, &out, &err), 0);
  CHECK(contains(out, "\"page_count\":1"));
  CHECK_EQ(run({"text", pdf}, &out, &err), 0);
  CHECK(contains(out, "Widget"));
  CHECK_EQ(run({"cells", pdf}, &out, &err), 0);
  CHECK(contains(out, "page_number"));
  CHECK_EQ(run({"cells", pdf, "--kind", "lines", "--format", "json"}, &out, &err), 0);
  CHECK(out.front() == '[');
  CHECK_EQ(run({"shapes", pdf}, &out, &err), 0);
  CHECK(contains(out, "line_width"));
  CHECK_EQ(run({"images", pdf}, &out, &err), 0);
  CHECK_EQ(run({"structure", pdf}, &out, &err), 0);
  CHECK(contains(out, "demo-postprocessing"));
  CHECK(contains(out, "Gizmo"));
}

TEST("cli: a missing PDF exits with 1") {
  std::string out, err;
  CHECK_EQ(run({"info", "test-work/none.pdf"}, &out, &err), 1);
  CHECK(contains(err, "error"));
}

TEST("cli: render, report --html and edit write timestamped files and never overwrite") {
  const fs::path out_dir = work_dir("cli-out");
  const std::string pdf = fixtures()[0].string();
  std::string out, err;
  CHECK_EQ(run({"render", pdf, "--out", out_dir.string(), "--timestamp", "T1"}, &out, &err), 0);
  CHECK(fs::exists(out_dir / "T1_t_text_document_page1.png"));
  CHECK_EQ(run({"report", pdf, "--html", "--out", out_dir.string(), "--timestamp", "T1"}, &out, &err), 0);
  CHECK(fs::exists(out_dir / "T1_t_text_document.json"));
  CHECK(fs::exists(out_dir / "T1_t_text_document_report.html"));
  CHECK_EQ(run({"report", pdf, "--out", out_dir.string(), "--timestamp", "T1"}, &out, &err), 0);
  CHECK(fs::exists(out_dir / "T1_t_text_document_2.json"));
  CHECK_EQ(run({"edit", pdf, "--out", out_dir.string(), "--timestamp", "T1"}, &out, &err), 0);
  CHECK(fs::exists(out_dir / "T1_t_text_document_edited.pdf"));
}

TEST("cli: demo with an empty input folder generates fixtures and every output") {
  const fs::path in_dir = work_dir("demo-in");
  const fs::path out_dir = work_dir("demo-out");
  std::string out, err;
  CHECK_EQ(run({"demo", "--input", in_dir.string(), "--out", out_dir.string(), "--timestamp", "20260101_120000"}, &out, &err), 0);
  CHECK(contains(out, "generating the demo fixtures"));
  CHECK(fs::exists(out_dir / "20260101_120000_report.html"));
  CHECK(fs::exists(out_dir / "20260101_120000_ruled_table.json"));
  CHECK(fs::exists(out_dir / "20260101_120000_ruled_table_tables.csv"));
  CHECK(fs::exists(out_dir / "20260101_120000_ruled_table_page1.png"));
  const std::string html = util::read_file(out_dir / "20260101_120000_report.html");
  CHECK(contains(html, "<html"));
  CHECK(!contains(html, "<script"));
}

TEST("cli: batch reads the input folder recursively") {
  const fs::path in_dir = work_dir("batch-in");
  const fs::path out_dir = work_dir("batch-out");
  fs::create_directories(in_dir / "sub" / "deeper");
  fs::copy_file(fixtures()[1], in_dir / "sub" / "deeper" / "a.pdf");
  std::string out, err;
  CHECK_EQ(run({"batch", "--input", in_dir.string(), "--out", out_dir.string(), "--timestamp", "T3"}, &out, &err), 0);
  CHECK(fs::exists(out_dir / "T3_a.json"));
  CHECK(fs::exists(out_dir / "T3_batch_summary.csv"));
  CHECK_EQ(run({"batch", "--input", "test-work/nope", "--out", out_dir.string()}, &out, &err), 2);
}

int main() { return dpdf_test::run_all(); }
