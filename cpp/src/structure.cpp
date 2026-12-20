#include "dpdf/structure.hpp"

#include <algorithm>
#include <cmath>
#include <numeric>

namespace dpdf_demo::structure {

std::vector<double> cluster(std::vector<double> values, double tol) {
  std::sort(values.begin(), values.end());
  std::vector<double> centres;
  double sum = 0;
  int count = 0;
  double last = 0;
  for (const double v : values) {
    if (count > 0 && v - last > tol) {
      centres.push_back(sum / count);
      sum = 0;
      count = 0;
    }
    sum += v;
    ++count;
    last = v;
  }
  if (count > 0) centres.push_back(sum / count);
  return centres;
}

namespace {

// Words of one table cell as a single string: words are put into text lines (centre within half a word
// height of the line's first word), lines top to bottom, words left to right, everything joined by a space.
std::string join_words(std::vector<const Cell*> words) {
  std::sort(words.begin(), words.end(), [](const Cell* a, const Cell* b) {
    if (a->box.cy() != b->box.cy()) return a->box.cy() > b->box.cy();
    return a->box.x0 < b->box.x0;
  });
  std::string out;
  std::size_t i = 0;
  while (i < words.size()) {
    const double ref = words[i]->box.cy();
    const double limit = 0.5 * words[i]->box.height();
    std::vector<const Cell*> row;
    while (i < words.size() && std::fabs(words[i]->box.cy() - ref) <= limit) row.push_back(words[i++]);
    std::sort(row.begin(), row.end(), [](const Cell* a, const Cell* b) { return a->box.x0 < b->box.x0; });
    for (const Cell* w : row) {
      if (!out.empty()) out += ' ';
      out += w->text;
    }
  }
  return out;
}

// Index of the interval [edges[k], edges[k+1]) that holds v, or -1.
int interval_index(const std::vector<double>& edges, double v) {
  for (std::size_t k = 0; k + 1 < edges.size(); ++k) {
    if (v >= edges[k] && v < edges[k + 1]) return static_cast<int>(k);
  }
  return -1;
}

struct UnionFind {
  explicit UnionFind(std::size_t n) : parent(n) { std::iota(parent.begin(), parent.end(), std::size_t{0}); }
  std::size_t find(std::size_t x) {
    while (parent[x] != x) x = parent[x] = parent[parent[x]];
    return x;
  }
  void join(std::size_t a, std::size_t b) { parent[find(a)] = find(b); }
  std::vector<std::size_t> parent;
};

}  // namespace

std::vector<Block> group_blocks(const std::vector<Cell>& lines) {
  std::vector<const Cell*> sorted;
  sorted.reserve(lines.size());
  for (const Cell& c : lines) sorted.push_back(&c);
  std::sort(sorted.begin(), sorted.end(), [](const Cell* a, const Cell* b) {
    if (a->box.y1 != b->box.y1) return a->box.y1 > b->box.y1;
    if (a->box.x0 != b->box.x0) return a->box.x0 < b->box.x0;
    return a->text < b->text;
  });

  std::vector<Block> blocks;
  for (const Cell* line : sorted) {
    const double h = line->box.height();
    Block* best = nullptr;
    double best_gap = 0;
    for (Block& b : blocks) {
      const double overlap = std::min(b.box.x1, line->box.x1) - std::max(b.box.x0, line->box.x0);
      if (overlap <= 0) continue;
      const double gap = b.box.y0 - line->box.y1;  // empty space between the block and the line
      if (gap > 0.75 * h || gap < -0.5 * h) continue;
      if (best == nullptr || std::fabs(gap) < std::fabs(best_gap)) {
        best = &b;
        best_gap = gap;
      }
    }
    if (best == nullptr) {
      blocks.push_back(Block{line->box, {line->text}});
    } else {
      best->lines.push_back(line->text);
      best->box.x0 = std::min(best->box.x0, line->box.x0);
      best->box.y0 = std::min(best->box.y0, line->box.y0);
      best->box.x1 = std::max(best->box.x1, line->box.x1);
      best->box.y1 = std::max(best->box.y1, line->box.y1);
    }
  }

  // Reading order: rows of blocks whose tops are close, top to bottom; inside a row left to right.
  std::sort(blocks.begin(), blocks.end(), [](const Block& a, const Block& b) {
    if (a.box.y1 != b.box.y1) return a.box.y1 > b.box.y1;
    return a.box.x0 < b.box.x0;
  });
  std::vector<Block> ordered;
  std::size_t i = 0;
  while (i < blocks.size()) {
    const double top = blocks[i].box.y1;
    std::size_t j = i;
    while (j < blocks.size() && top - blocks[j].box.y1 <= 2.0) ++j;
    std::sort(blocks.begin() + static_cast<std::ptrdiff_t>(i), blocks.begin() + static_cast<std::ptrdiff_t>(j),
              [](const Block& a, const Block& b) { return a.box.x0 < b.box.x0; });
    for (std::size_t k = i; k < j; ++k) ordered.push_back(std::move(blocks[k]));
    i = j;
  }
  return ordered;
}

std::vector<Table> detect_tables(const std::vector<Box>& horizontal, const std::vector<Box>& vertical,
                                 const std::vector<Cell>& words, double tol) {
  const std::size_t nh = horizontal.size();
  const std::size_t nv = vertical.size();
  std::vector<Table> tables;
  if (nh < 3 || nv < 3) return tables;  // a 2x2 grid needs three lines each way

  // Lines that touch belong to one grid.
  UnionFind uf(nh + nv);
  for (std::size_t i = 0; i < nh; ++i) {
    const Box& h = horizontal[i];
    const double y = (h.y0 + h.y1) / 2;
    for (std::size_t j = 0; j < nv; ++j) {
      const Box& v = vertical[j];
      const double x = (v.x0 + v.x1) / 2;
      if (x >= h.x0 - tol && x <= h.x1 + tol && y >= v.y0 - tol && y <= v.y1 + tol) uf.join(i, nh + j);
    }
  }

  // Components in order of their first line, so the output is deterministic.
  std::vector<std::size_t> roots;
  for (std::size_t k = 0; k < nh + nv; ++k) {
    const std::size_t r = uf.find(k);
    if (std::find(roots.begin(), roots.end(), r) == roots.end()) roots.push_back(r);
  }

  for (const std::size_t root : roots) {
    std::vector<double> ys, xs;
    for (std::size_t i = 0; i < nh; ++i) {
      if (uf.find(i) == root) ys.push_back((horizontal[i].y0 + horizontal[i].y1) / 2);
    }
    for (std::size_t j = 0; j < nv; ++j) {
      if (uf.find(nh + j) == root) xs.push_back((vertical[j].x0 + vertical[j].x1) / 2);
    }
    std::vector<double> row_edges = cluster(ys, tol);  // ascending
    std::vector<double> col_edges = cluster(xs, tol);
    if (row_edges.size() < 3 || col_edges.size() < 3) continue;  // fewer than 2 rows or 2 columns
    std::reverse(row_edges.begin(), row_edges.end());  // top to bottom: descending y

    Table t;
    t.rows = static_cast<int>(row_edges.size()) - 1;
    t.cols = static_cast<int>(col_edges.size()) - 1;
    t.box = Box{col_edges.front(), row_edges.back(), col_edges.back(), row_edges.front()};

    // interval_index needs ascending edges, so look rows up in the ascending copy and flip the index.
    std::vector<double> rows_asc(row_edges.rbegin(), row_edges.rend());
    std::vector<std::vector<std::vector<const Cell*>>> buckets(
        static_cast<std::size_t>(t.rows), std::vector<std::vector<const Cell*>>(static_cast<std::size_t>(t.cols)));
    for (const Cell& w : words) {
      const int c = interval_index(col_edges, w.box.cx());
      const int r_asc = interval_index(rows_asc, w.box.cy());
      if (c < 0 || r_asc < 0) continue;
      const int r = t.rows - 1 - r_asc;
      buckets[static_cast<std::size_t>(r)][static_cast<std::size_t>(c)].push_back(&w);
    }
    t.cells.assign(static_cast<std::size_t>(t.rows), std::vector<std::string>(static_cast<std::size_t>(t.cols)));
    for (int r = 0; r < t.rows; ++r) {
      for (int c = 0; c < t.cols; ++c) {
        t.cells[static_cast<std::size_t>(r)][static_cast<std::size_t>(c)] =
            join_words(buckets[static_cast<std::size_t>(r)][static_cast<std::size_t>(c)]);
      }
    }
    tables.push_back(std::move(t));
  }

  // Report tables top to bottom, then left to right.
  std::stable_sort(tables.begin(), tables.end(), [](const Table& a, const Table& b) {
    if (a.box.y1 != b.box.y1) return a.box.y1 > b.box.y1;
    return a.box.x0 < b.box.x0;
  });
  return tables;
}

Structure analyze(const std::vector<Cell>& lines, const std::vector<Cell>& words,
                  const std::vector<Box>& horizontal, const std::vector<Box>& vertical) {
  Structure s;
  s.tables = detect_tables(horizontal, vertical, words);
  std::vector<Cell> outside;
  for (const Cell& l : lines) {
    const bool in_table = std::any_of(s.tables.begin(), s.tables.end(),
                                      [&](const Table& t) { return t.box.contains(l.box.cx(), l.box.cy()); });
    if (!in_table) outside.push_back(l);
  }
  s.blocks = group_blocks(outside);
  return s;
}

}  // namespace dpdf_demo::structure
