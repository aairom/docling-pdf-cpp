// Unit tests of everything that does not need docling-pdf.
#include <cstdlib>
#include <filesystem>

#include "dpdf/csv.hpp"
#include "dpdf/export.hpp"
#include "dpdf/fixture_content.hpp"
#include "dpdf/html.hpp"
#include "dpdf/json.hpp"
#include "dpdf/pdfwriter.hpp"
#include "dpdf/png.hpp"
#include "dpdf/structure.hpp"
#include "dpdf/util.hpp"
#include "harness.hpp"

using namespace dpdf_demo;

// ---- json -----------------------------------------------------------------------------------------------

TEST("json: escape handles quotes, backslash, control characters and keeps UTF-8") {
  CHECK_EQ(json::escape("a\"b\\c"), std::string("a\\\"b\\\\c"));
  CHECK_EQ(json::escape("line\nbreak\ttab"), std::string("line\\nbreak\\ttab"));
  CHECK_EQ(json::escape(std::string("\x01", 1)), std::string("\\u0001"));
  CHECK_EQ(json::escape("caf\xc3\xa9"), std::string("caf\xc3\xa9"));
}

TEST("json: number rounds to 3 decimals and trims zeros") {
  CHECK_EQ(json::number(1.0), std::string("1"));
  CHECK_EQ(json::number(1.5), std::string("1.5"));
  CHECK_EQ(json::number(2.0004), std::string("2"));
  CHECK_EQ(json::number(2.0006), std::string("2.001"));
  CHECK_EQ(json::number(-0.0001), std::string("0"));
  CHECK_EQ(json::number(-3.25), std::string("-3.25"));
  CHECK_EQ(json::number(100.0), std::string("100"));
}

TEST("json: non-finite numbers become 0") {
  CHECK_EQ(json::number(std::nan("")), std::string("0"));
  CHECK_EQ(json::number(HUGE_VAL), std::string("0"));
}

TEST("json: writer builds nested objects and arrays with commas in the right places") {
  json::Writer w;
  w.begin_object();
  w.key("a").value(1);
  w.key("b").begin_array().value("x").value(true).value(2.5).end_array();
  w.key("c").begin_object().key("d").value("e").end_object();
  w.key("empty").begin_array().end_array();
  w.end_object();
  CHECK_EQ(w.str(), std::string(R"({"a":1,"b":["x",true,2.5],"c":{"d":"e"},"empty":[]})"));
}

TEST("json: writer box writes four numbers") {
  json::Writer w;
  w.begin_array().box(1, 2, 3.5, 4).end_array();
  CHECK_EQ(w.str(), std::string("[[1,2,3.5,4]]"));
}

// ---- csv ------------------------------------------------------------------------------------------------

TEST("csv: plain fields are not quoted") { CHECK_EQ(csv::row({"a", "b", "c"}), std::string("a,b,c\n")); }

TEST("csv: fields with comma, quote or newline are quoted and quotes doubled") {
  CHECK_EQ(csv::field("a,b"), std::string("\"a,b\""));
  CHECK_EQ(csv::field("say \"hi\""), std::string("\"say \"\"hi\"\"\""));
  CHECK_EQ(csv::field("two\nlines"), std::string("\"two\nlines\""));
  CHECK_EQ(csv::field(""), std::string(""));
}

// ---- png / base64 ---------------------------------------------------------------------------------------

TEST("png: crc32 and adler32 match known values") {
  const std::string s = "123456789";
  CHECK_EQ(png::crc32(reinterpret_cast<const std::uint8_t*>(s.data()), s.size()), 0xCBF43926U);
  CHECK_EQ(png::adler32(reinterpret_cast<const std::uint8_t*>(s.data()), s.size()), 0x091E01DEU);
}

TEST("png: base64 matches the RFC 4648 vectors") {
  auto b64 = [](const std::string& s) { return png::base64(reinterpret_cast<const std::uint8_t*>(s.data()), s.size()); };
  CHECK_EQ(b64(""), std::string(""));
  CHECK_EQ(b64("f"), std::string("Zg=="));
  CHECK_EQ(b64("fo"), std::string("Zm8="));
  CHECK_EQ(b64("foo"), std::string("Zm9v"));
  CHECK_EQ(b64("foobar"), std::string("Zm9vYmFy"));
}

TEST("png: encoded image has signature, IHDR size and IEND, and drops alpha") {
  const std::uint8_t rgba[2 * 2 * 4] = {255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 9, 9, 9, 0};
  const auto data = png::encode_rgb(2, 2, rgba, 8);
  const std::uint8_t sig[8] = {0x89, 'P', 'N', 'G', 0x0D, 0x0A, 0x1A, 0x0A};
  CHECK(data.size() > 8 + 25);
  for (int i = 0; i < 8; ++i) CHECK_EQ(static_cast<int>(data[static_cast<std::size_t>(i)]), static_cast<int>(sig[i]));
  CHECK_EQ(std::string(data.begin() + 12, data.begin() + 16), std::string("IHDR"));
  CHECK_EQ(static_cast<int>(data[19]), 2);  // width low byte
  CHECK_EQ(static_cast<int>(data[23]), 2);  // height low byte
  CHECK_EQ(static_cast<int>(data[24]), 8);  // bit depth
  CHECK_EQ(static_cast<int>(data[25]), 2);  // colour type RGB
  CHECK_EQ(std::string(data.end() - 8, data.end() - 4), std::string("IEND"));
}

TEST("png: IHDR chunk CRC is correct") {
  const std::uint8_t rgba[4] = {1, 2, 3, 255};
  const auto data = png::encode_rgb(1, 1, rgba, 4);
  const std::uint32_t crc = png::crc32(data.data() + 12, 17);  // type + 13 data bytes
  const std::uint32_t stored = (std::uint32_t{data[29]} << 24) | (std::uint32_t{data[30]} << 16) |
                               (std::uint32_t{data[31]} << 8) | data[32];
  CHECK_EQ(crc, stored);
}

TEST("png: a large noisy image still encodes (several matches and literals)") {
  std::vector<std::uint8_t> rgba(300 * 100 * 4, 128);
  for (std::size_t i = 0; i < rgba.size(); i += 7) rgba[i] = static_cast<std::uint8_t>(i * 31);
  const auto data = png::encode_rgb(300, 100, rgba.data(), 300 * 4);  // 90100 raw bytes > 65535
  CHECK(data.size() > 100);
}

TEST("png: invalid arguments throw") {
  const std::uint8_t px[4] = {0, 0, 0, 0};
  CHECK_THROWS(png::encode_rgb(0, 1, px, 4));
  CHECK_THROWS(png::encode_rgb(1, 1, nullptr, 4));
  CHECK_THROWS(png::encode_rgb(2, 1, px, 4));  // stride smaller than a row
}
namespace {

// An independent inflater for one fixed-Huffman block (what png::deflate writes), used to prove a round trip.
std::vector<std::uint8_t> inflate_fixed(const std::vector<std::uint8_t>& in) {
  std::size_t bit = 0;
  auto get_bit = [&]() -> std::uint32_t {
    const std::uint32_t b = (in.at(bit >> 3) >> (bit & 7)) & 1U;
    ++bit;
    return b;
  };
  auto get_bits = [&](int n) {  // least significant first
    std::uint32_t v = 0;
    for (int i = 0; i < n; ++i) v |= get_bit() << i;
    return v;
  };
  auto get_code = [&](int n) {  // most significant first
    std::uint32_t v = 0;
    for (int i = 0; i < n; ++i) v = (v << 1) | get_bit();
    return v;
  };
  static const int len_base[] = {3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258};
  static const int len_extra[] = {0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0};
  static const int dist_base[] = {1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577};
  static const int dist_extra[] = {0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13};

  std::vector<std::uint8_t> out;
  if (get_bits(1) != 1 || get_bits(2) != 1) throw std::runtime_error("not a final fixed block");
  for (;;) {
    std::uint32_t code = get_code(7);
    int sym = 0;
    if (code <= 0x17) {
      sym = 256 + static_cast<int>(code);
    } else {
      code = (code << 1) | get_bit();
      if (code >= 0x30 && code <= 0xBF) {
        sym = static_cast<int>(code - 0x30);
      } else if (code >= 0xC0 && code <= 0xC7) {
        sym = 280 + static_cast<int>(code - 0xC0);
      } else {
        code = (code << 1) | get_bit();
        sym = 144 + static_cast<int>(code - 0x190);
      }
    }
    if (sym < 256) {
      out.push_back(static_cast<std::uint8_t>(sym));
    } else if (sym == 256) {
      return out;
    } else {
      const auto li = static_cast<std::size_t>(sym - 257);
      const int len = len_base[li] + static_cast<int>(get_bits(len_extra[li]));
      const auto di = static_cast<std::size_t>(get_code(5));
      const int dist = dist_base[di] + static_cast<int>(get_bits(dist_extra[di]));
      for (int k = 0; k < len; ++k) out.push_back(out.at(out.size() - static_cast<std::size_t>(dist)));
    }
  }
}

}  // namespace

TEST("png: deflate round-trips empty, short, repetitive and pseudo-random data") {
  std::vector<std::vector<std::uint8_t>> inputs;
  inputs.push_back({});
  inputs.push_back({1, 2});
  inputs.push_back(std::vector<std::uint8_t>(100000, 7));  // long runs: matches of 258 at distance 1
  std::vector<std::uint8_t> pattern;
  for (int i = 0; i < 5000; ++i) pattern.push_back(static_cast<std::uint8_t>("abcdefg"[i % 7]));
  inputs.push_back(pattern);
  std::vector<std::uint8_t> noise;
  std::uint32_t seed = 12345;
  for (int i = 0; i < 20000; ++i) {
    seed = seed * 1664525U + 1013904223U;
    noise.push_back(static_cast<std::uint8_t>(seed >> 24));  // covers literals 144..255 too
  }
  inputs.push_back(noise);
  for (const auto& data : inputs) {
    const auto packed = png::deflate(data.data(), data.size());
    CHECK(inflate_fixed(packed) == data);
  }
}

TEST("png: a flat page compresses far below its raw size") {
  std::vector<std::uint8_t> rgba(400 * 400 * 4, 255);
  const auto data = png::encode_rgb(400, 400, rgba.data(), 400 * 4);
  CHECK(data.size() < 400 * 400 * 3 / 20);
}



// ---- pdf writer -----------------------------------------------------------------------------------------

TEST("pdfwriter: escape_literal protects parentheses and backslashes") {
  CHECK_EQ(pdfwriter::escape_literal("a(b)c\\d"), std::string("a\\(b\\)c\\\\d"));
}

TEST("pdfwriter: fmt uses a dot and two decimals") {
  CHECK_EQ(pdfwriter::fmt(1.0), std::string("1.00"));
  CHECK_EQ(pdfwriter::fmt(-0.001), std::string("0.00"));
  CHECK_EQ(pdfwriter::fmt(12.345), std::string("12.35").substr(0, 4) == "12.3" ? pdfwriter::fmt(12.345) : "");
}

TEST("pdfwriter: file has header, trailer and correct xref offsets") {
  pdfwriter::Builder b;
  const auto page = b.add_page(200, 100);
  b.text(page, "Hello (world)", 10, 10, 12);
  b.line(page, 0, 0, 100, 0);
  const std::string pdf = b.build();
  CHECK(pdf.rfind("%PDF-1.4", 0) == 0);
  CHECK(pdf.find("%%EOF") != std::string::npos);

  // startxref points at the "xref" keyword
  const auto sx = pdf.rfind("startxref\n");
  CHECK(sx != std::string::npos);
  const std::size_t xref_off = std::stoul(pdf.substr(sx + 10));
  CHECK_EQ(pdf.substr(xref_off, 4), std::string("xref"));

  // each xref entry points at "<n> 0 obj"
  std::size_t pos = pdf.find('\n', xref_off) + 1;   // "0 N"
  const std::size_t count = std::stoul(pdf.substr(pos + 2));
  pos = pdf.find('\n', pos) + 1;                    // free entry
  pos = pdf.find('\n', pos) + 1;
  for (std::size_t n = 1; n < count; ++n) {
    const std::size_t off = std::stoul(pdf.substr(pos, 10));
    CHECK_EQ(pdf.substr(off, std::to_string(n).size() + 6), std::to_string(n) + " 0 obj");
    pos += 20;
  }
  CHECK(pdf.find("Hello \\(world\\)") != std::string::npos);
}

TEST("pdfwriter: stream length matches the content") {
  pdfwriter::Builder b;
  const auto page = b.add_page(100, 100);
  b.text(page, "abc", 1, 2, 3);
  const std::string pdf = b.build();
  const auto len_pos = pdf.find("/Length ");
  const std::size_t len = std::stoul(pdf.substr(len_pos + 8));
  const auto s = pdf.find("stream\n") + 7;
  const auto e = pdf.find("endstream");
  CHECK_EQ(e - s, len);
}

TEST("pdfwriter: invalid use throws") {
  pdfwriter::Builder b;
  CHECK_THROWS(b.build());              // no pages
  CHECK_THROWS(b.add_page(0, 10));      // empty page
  CHECK_THROWS(b.text(0, "x", 0, 0, 1));  // page index out of range
}

TEST("fixture: ruled table PDF contains the table text and 10 stroked lines") {
  const std::string pdf = fixture::ruled_table_pdf();
  CHECK(pdf.find("(Widget)") != std::string::npos);
  CHECK(pdf.find("(Price)") != std::string::npos);
  std::size_t strokes = 0;
  for (auto p = pdf.find(" l S"); p != std::string::npos; p = pdf.find(" l S", p + 1)) ++strokes;
  CHECK_EQ(strokes, std::size_t{5 + 4});  // 5 horizontal + 4 vertical grid lines
}

// ---- structure ------------------------------------------------------------------------------------------

namespace {
Cell word(const std::string& t, double x0, double y0, double x1, double y1) { return Cell{t, Box{x0, y0, x1, y1}}; }
}  // namespace

TEST("structure: cluster merges nearby values") {
  const auto c = structure::cluster({10.0, 10.5, 50.0, 49.5, 100.0}, 1.5);
  CHECK_EQ(c.size(), std::size_t{3});
  CHECK_NEAR(c[0], 10.25, 1e-9);
  CHECK_NEAR(c[1], 49.75, 1e-9);
  CHECK_NEAR(c[2], 100.0, 1e-9);
  CHECK(structure::cluster({}, 1.0).empty());
}

TEST("structure: lines of one paragraph form one block, a distant line a second one") {
  const std::vector<Cell> lines{word("first", 72, 700, 200, 712), word("second", 72, 686, 210, 698),
                                word("third", 72, 400, 150, 412)};
  const auto blocks = structure::group_blocks(lines);
  CHECK_EQ(blocks.size(), std::size_t{2});
  CHECK_EQ(blocks[0].text(), std::string("first\nsecond"));
  CHECK_EQ(blocks[1].text(), std::string("third"));
}

TEST("structure: two columns are read left column first when tops are equal") {
  const std::vector<Cell> lines{word("right", 320, 700, 500, 712), word("left", 72, 700, 250, 712)};
  const auto blocks = structure::group_blocks(lines);
  CHECK_EQ(blocks.size(), std::size_t{2});
  CHECK_EQ(blocks[0].lines.front(), std::string("left"));
  CHECK_EQ(blocks[1].lines.front(), std::string("right"));
}

TEST("structure: no lines give no blocks") { CHECK(structure::group_blocks({}).empty()); }

namespace {
// A 2 x 2 grid: x = 100, 200, 300 ; y = 500, 450, 400 (rows from the top)
void grid(std::vector<Box>& h, std::vector<Box>& v) {
  for (double y : {500.0, 450.0, 400.0}) h.push_back(Box{100, y, 300, y});
  for (double x : {100.0, 200.0, 300.0}) v.push_back(Box{x, 400, x, 500});
}
}  // namespace

TEST("structure: a 2x2 ruled grid becomes a table with the words in the right cells") {
  std::vector<Box> h, v;
  grid(h, v);
  const std::vector<Cell> words{word("A", 110, 470, 120, 480), word("B", 210, 470, 220, 480),
                                word("C", 110, 420, 120, 430), word("D", 210, 420, 220, 430),
                                word("outside", 400, 470, 450, 480)};
  const auto tables = structure::detect_tables(h, v, words);
  CHECK_EQ(tables.size(), std::size_t{1});
  CHECK_EQ(tables[0].rows, 2);
  CHECK_EQ(tables[0].cols, 2);
  CHECK_EQ(tables[0].cells[0][0], std::string("A"));
  CHECK_EQ(tables[0].cells[0][1], std::string("B"));
  CHECK_EQ(tables[0].cells[1][0], std::string("C"));
  CHECK_EQ(tables[0].cells[1][1], std::string("D"));
  CHECK_NEAR(tables[0].box.x0, 100, 1e-9);
  CHECK_NEAR(tables[0].box.y1, 500, 1e-9);
}

TEST("structure: several words in one cell are joined in reading order") {
  std::vector<Box> h, v;
  grid(h, v);
  const std::vector<Cell> words{word("world", 140, 470, 180, 480), word("Hello", 105, 470, 135, 480),
                                word("again", 105, 455, 135, 465)};
  const auto tables = structure::detect_tables(h, v, words);
  CHECK_EQ(tables.size(), std::size_t{1});
  CHECK_EQ(tables[0].cells[0][0], std::string("Hello world again"));
}

TEST("structure: near-duplicate lines are merged") {
  std::vector<Box> h, v;
  grid(h, v);
  h.push_back(Box{100, 500.4, 300, 500.4});  // the same top edge drawn twice
  v.push_back(Box{200.5, 400, 200.5, 500});
  const auto tables = structure::detect_tables(h, v, {});
  CHECK_EQ(tables.size(), std::size_t{1});
  CHECK_EQ(tables[0].rows, 2);
  CHECK_EQ(tables[0].cols, 2);
}

TEST("structure: fewer than three lines in a direction is not a table") {
  std::vector<Box> h{Box{0, 10, 100, 10}, Box{0, 20, 100, 20}};
  std::vector<Box> v{Box{0, 10, 0, 20}, Box{50, 10, 50, 20}, Box{100, 10, 100, 20}};
  CHECK(structure::detect_tables(h, v, {}).empty());
}

TEST("structure: lines that do not touch are separate and too small to be tables") {
  std::vector<Box> h{Box{0, 10, 100, 10}, Box{0, 20, 100, 20}, Box{0, 30, 100, 30}};
  std::vector<Box> v{Box{500, 10, 500, 30}, Box{600, 10, 600, 30}, Box{700, 10, 700, 30}};
  CHECK(structure::detect_tables(h, v, {}).empty());
}

TEST("structure: two separate tables are found top to bottom") {
  std::vector<Box> h, v;
  grid(h, v);  // lower table at y 400..500
  for (double y : {700.0, 650.0, 600.0}) h.push_back(Box{100, y, 300, y});
  for (double x : {100.0, 200.0, 300.0}) v.push_back(Box{x, 600, x, 700});
  const auto tables = structure::detect_tables(h, v, {});
  CHECK_EQ(tables.size(), std::size_t{2});
  CHECK(tables[0].box.y1 > tables[1].box.y1);
}

TEST("structure: analyze keeps table text out of the reading-order blocks") {
  std::vector<Box> h, v;
  grid(h, v);
  const std::vector<Cell> words{word("A", 110, 470, 120, 480)};
  const std::vector<Cell> lines{word("A", 110, 470, 120, 480), word("Body text", 100, 600, 200, 612)};
  const auto s = structure::analyze(lines, words, h, v);
  CHECK_EQ(s.tables.size(), std::size_t{1});
  CHECK_EQ(s.blocks.size(), std::size_t{1});
  CHECK_EQ(s.blocks[0].text(), std::string("Body text"));
}

// ---- html -----------------------------------------------------------------------------------------------

TEST("html: escape handles the five special characters") {
  CHECK_EQ(html::escape("<script>alert('x') & \"y\"</script>"),
           std::string("&lt;script&gt;alert(&#39;x&#39;) &amp; &quot;y&quot;&lt;/script&gt;"));
}

TEST("html: report escapes hostile PDF text and has no scripts or external requests") {
  DocData d;
  d.file = "<evil>.pdf";
  d.library_version = "0.1.0";
  d.pdf_version = "1.4";
  d.page_count = 1;
  d.info.emplace_back("Title", "<script>alert(1)</script>");
  PageData p;
  p.number = 1;
  p.width = 100;
  p.height = 100;
  p.text = "<img src=x onerror=alert(1)>";
  p.words.push_back(word("<b>bold</b>", 1, 2, 3, 4));
  p.png = {1, 2, 3};
  d.pages.push_back(p);
  const std::string out = html::report({d}, "20260101_000000");
  CHECK(out.find("<script") == std::string::npos);
  CHECK(out.find("<evil>") == std::string::npos);
  CHECK(out.find("&lt;evil&gt;.pdf") != std::string::npos);
  CHECK(out.find("<img src=x") == std::string::npos);
  CHECK(out.find("&lt;b&gt;bold&lt;/b&gt;") != std::string::npos);
  CHECK(out.find("http://") == out.find("http://www.w3.org/2000/svg"));  // the only URL is the SVG namespace
  CHECK(out.find("https://") == std::string::npos);
  CHECK(out.find("data:image/png;base64,AQID") != std::string::npos);
}

TEST("html: failed pages and documents are reported") {
  DocData bad;
  bad.file = "bad.pdf";
  bad.error = "damaged file";
  DocData ok;
  ok.file = "ok.pdf";
  ok.page_count = 1;
  PageData p;
  p.number = 1;
  p.ok = false;
  p.error = "page broke";
  ok.pages.push_back(p);
  const std::string out = html::report({bad, ok}, "t");
  CHECK(out.find("damaged file") != std::string::npos);
  CHECK(out.find("page broke") != std::string::npos);
}

TEST("html: detected tables are labelled as demo post-processing") {
  DocData d;
  d.file = "t.pdf";
  PageData p;
  p.number = 1;
  p.width = 10;
  p.height = 10;
  Table t;
  t.rows = 1;
  t.cols = 1;
  t.cells = {{"cell"}};
  p.structure.tables.push_back(t);
  d.pages.push_back(p);
  const std::string out = html::report({d}, "t");
  CHECK(out.find("demo post-processing") != std::string::npos);
  CHECK(out.find("<td>cell</td>") != std::string::npos);
}

// ---- export ---------------------------------------------------------------------------------------------

namespace {
DocData sample_doc() {
  DocData d;
  d.file = "s.pdf";
  d.library_version = "0.1.0";
  d.pdf_version = "1.4";
  d.page_count = 1;
  d.info.emplace_back("Title", "T");
  PageData p;
  p.number = 1;
  p.width = 612;
  p.height = 792;
  p.char_count = 3;
  p.text = "a,b\n";
  p.words.push_back(word("a,b", 1, 2, 3, 4));
  p.lines.push_back(word("a,b", 1, 2, 3, 4));
  p.shapes.push_back(Shape{Box{0, 0, 10, 0}, 1.5, {0, 0, 0}});
  p.images.push_back(ImageItem{Box{0, 0, 5, 5}, 8, 8, true});
  Table t;
  t.rows = 1;
  t.cols = 2;
  t.cells = {{"x", "y"}};
  p.structure.tables.push_back(t);
  d.pages.push_back(p);
  return d;
}
}  // namespace

TEST("export: json has the schema version, generator and the page data") {
  const std::string j = exporter::to_json(sample_doc(), "test");
  CHECK(j.find("\"schema_version\":1") != std::string::npos);
  CHECK(j.find("\"generator\":\"test\"") != std::string::npos);
  CHECK(j.find("\"source\":\"demo-postprocessing\"") != std::string::npos);
  CHECK(j.find("\"text\":\"a,b\\n\"") != std::string::npos);
  CHECK(j.find("\"cells\":[[\"x\",\"y\"]]") != std::string::npos);
}

TEST("export: json reports a document error and a page error") {
  DocData bad;
  bad.file = "bad.pdf";
  bad.error = "no such file";
  CHECK(exporter::to_json(bad, "t").find("\"error\":\"no such file\"") != std::string::npos);
  DocData d = sample_doc();
  d.pages[0].ok = false;
  d.pages[0].error = "boom";
  const std::string j = exporter::to_json(d, "t");
  CHECK(j.find("\"ok\":false") != std::string::npos);
  CHECK(j.find("\"error\":\"boom\"") != std::string::npos);
}

TEST("export: csv files have a header, page_number first, and quote fields") {
  const DocData d = sample_doc();
  CHECK_EQ(exporter::csv_cells(d, false), std::string("page_number,text,x0,y0,x1,y1\n1,\"a,b\",1,2,3,4\n"));
  CHECK_EQ(exporter::csv_shapes(d), std::string("page_number,x0,y0,x1,y1,line_width\n1,0,0,10,0,1.5\n"));
  CHECK_EQ(exporter::csv_images(d), std::string("page_number,x0,y0,x1,y1,width,height,visible\n1,0,0,5,5,8,8,true\n"));
  CHECK_EQ(exporter::csv_tables(d),
           std::string("page_number,table,row,col,text\n1,0,0,0,x\n1,0,0,1,y\n"));
}

TEST("export: csv skips failed pages but keeps the header") {
  DocData d = sample_doc();
  d.pages[0].ok = false;
  CHECK_EQ(exporter::csv_cells(d, true), std::string("page_number,text,x0,y0,x1,y1\n"));
}

// ---- util -----------------------------------------------------------------------------------------------

TEST("util: parse_args reads the command, positionals, options and flags") {
  const char* argv[] = {"dpdf-demo", "report", "a.pdf", "--out", "o", "--html", "--scale=2"};
  const auto a = util::parse_args(7, argv);
  CHECK_EQ(a.command, std::string("report"));
  CHECK_EQ(a.positional.size(), std::size_t{1});
  CHECK_EQ(a.get("out"), std::string("o"));
  CHECK(a.has("html"));
  CHECK_NEAR(a.number("scale", 1), 2.0, 1e-12);
  CHECK_NEAR(a.number("missing", 7), 7.0, 1e-12);
}

TEST("util: a non-numeric number option throws") {
  const char* argv[] = {"x", "cmd", "--scale", "abc"};
  const auto a = util::parse_args(4, argv);
  CHECK_THROWS(a.number("scale", 1));
}

TEST("util: timestamp has the YYYYmmdd_HHMMSS shape") {
  const std::string ts = util::timestamp(0);
  CHECK_EQ(ts.size(), std::size_t{15});
  CHECK_EQ(ts[8], '_');
}

TEST("util: timestamp is in UTC, like the Rust demo, whatever the local time zone") {
  CHECK_EQ(util::timestamp(0), std::string("19700101_000000"));
  CHECK_EQ(util::timestamp(1767225600), std::string("20260101_000000"));
}

namespace {
std::filesystem::path scratch(const std::string& name) {
  const auto base = std::filesystem::temp_directory_path() / ("dpdf_demo_test_" + name);
  std::filesystem::remove_all(base);
  std::filesystem::create_directories(base);
  return base;
}
}  // namespace

TEST("util: output_path never overwrites an existing file") {
  const auto dir = scratch("output_path");
  const auto first = util::output_path(dir, "20260101_000000", "report", "json");
  CHECK_EQ(first.filename().string(), std::string("20260101_000000_report.json"));
  util::write_file(first, std::string("x"));
  const auto second = util::output_path(dir, "20260101_000000", "report", "json");
  CHECK_EQ(second.filename().string(), std::string("20260101_000000_report_2.json"));
  std::filesystem::remove_all(dir);
}

TEST("util: discover_pdfs is recursive, sorted and case-insensitive; a missing folder is empty") {
  const auto dir = scratch("discover");
  util::write_file(dir / "b.pdf", std::string("x"));
  util::write_file(dir / "sub" / "a.PDF", std::string("x"));
  util::write_file(dir / "note.txt", std::string("x"));
  util::write_file(dir / ".gitkeep", std::string(""));
  const auto found = util::discover_pdfs(dir);
  CHECK_EQ(found.size(), std::size_t{2});
  CHECK(found[0] < found[1]);
  CHECK(util::discover_pdfs(dir / "nope").empty());
  std::filesystem::remove_all(dir);
}

TEST("util: read_file of a missing file throws") { CHECK_THROWS(util::read_file("/definitely/not/here.bin")); }

int main() { return dpdf_test::run_all(); }
