// DEMO POST-PROCESSING (not part of docling-pdf): reading order and ruled tables, built only from the
// primitives the library provides (line cells, word cells and stroked shape lines).
//
// Reading order: line cells are grouped into blocks by vertical proximity and horizontal overlap, and the
//   blocks are ordered top to bottom, left to right within a row.
// Ruled tables: horizontal and vertical stroked lines that touch form a grid; each word is assigned to the
//   grid cell that holds its centre.
// Limits (see Docs/PostProcessing.md): ruled tables only, no merged cells, no rotated pages.
#pragma once

#include <vector>

#include "dpdf/model.hpp"

namespace dpdf_demo::structure {

// Tolerance in PDF points for "the same line" and "touching lines".
inline constexpr double kLineTolerance = 1.5;

// Sorted cluster centres: values within `tol` of the previous value fall into one cluster, a cluster is
// represented by its mean. Returns the means in ascending order.
std::vector<double> cluster(std::vector<double> values, double tol);

// Groups text lines into blocks and returns them in reading order.
std::vector<Block> group_blocks(const std::vector<Cell>& lines);

// Finds ruled tables. `horizontal` and `vertical` are stroked axis-aligned segments.
std::vector<Table> detect_tables(const std::vector<Box>& horizontal, const std::vector<Box>& vertical,
                                 const std::vector<Cell>& words, double tol = kLineTolerance);

// Tables first, then the blocks of the lines outside every table.
Structure analyze(const std::vector<Cell>& lines, const std::vector<Cell>& words,
                  const std::vector<Box>& horizontal, const std::vector<Box>& vertical);

}  // namespace dpdf_demo::structure
