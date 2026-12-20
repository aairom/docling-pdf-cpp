// Dependency-free PNG encoder (LZ77 + fixed-Huffman deflate) and base64.
#pragma once

#include <algorithm>
#include <array>
#include <cstdint>
#include <stdexcept>
#include <string>
#include <vector>

namespace dpdf_demo::png {

inline std::uint32_t crc32(const std::uint8_t* data, std::size_t size, std::uint32_t crc = 0) {
  static const std::array<std::uint32_t, 256> table = [] {
    std::array<std::uint32_t, 256> t{};
    for (std::uint32_t n = 0; n < 256; ++n) {
      std::uint32_t c = n;
      for (int k = 0; k < 8; ++k) c = (c & 1U) ? 0xEDB88320U ^ (c >> 1) : c >> 1;
      t[n] = c;
    }
    return t;
  }();
  crc = ~crc;
  for (std::size_t i = 0; i < size; ++i) crc = table[(crc ^ data[i]) & 0xFFU] ^ (crc >> 8);
  return ~crc;
}

inline std::uint32_t adler32(const std::uint8_t* data, std::size_t size) {
  std::uint32_t a = 1, b = 0;
  for (std::size_t i = 0; i < size; ++i) {
    a = (a + data[i]) % 65521U;
    b = (b + a) % 65521U;
  }
  return (b << 16) | a;
}

namespace detail {
inline void put32(std::vector<std::uint8_t>& out, std::uint32_t v) {
  out.push_back(static_cast<std::uint8_t>(v >> 24));
  out.push_back(static_cast<std::uint8_t>(v >> 16));
  out.push_back(static_cast<std::uint8_t>(v >> 8));
  out.push_back(static_cast<std::uint8_t>(v));
}

// One PNG chunk: length, type, data, CRC over type and data.
inline void chunk(std::vector<std::uint8_t>& out, const char type[4], const std::vector<std::uint8_t>& data) {
  put32(out, static_cast<std::uint32_t>(data.size()));
  std::vector<std::uint8_t> body(type, type + 4);
  body.insert(body.end(), data.begin(), data.end());
  out.insert(out.end(), body.begin(), body.end());
  put32(out, crc32(body.data(), body.size()));
}
// Bit writer for deflate: bits go out least significant first; Huffman codes are sent most significant first.
class BitWriter {
 public:
  void bits(std::uint32_t value, int count) {
    for (int i = 0; i < count; ++i) put_bit((value >> i) & 1U);
  }
  void code(std::uint32_t value, int count) {
    for (int i = count - 1; i >= 0; --i) put_bit((value >> i) & 1U);
  }
  std::vector<std::uint8_t> finish() {
    if (used_ != 0) out_.push_back(cur_);
    return std::move(out_);
  }

 private:
  void put_bit(std::uint32_t b) {
    cur_ = static_cast<std::uint8_t>(cur_ | (b << used_));
    if (++used_ == 8) {
      out_.push_back(cur_);
      cur_ = 0;
      used_ = 0;
    }
  }
  std::vector<std::uint8_t> out_;
  std::uint8_t cur_ = 0;
  int used_ = 0;
};

inline constexpr std::array<int, 29> kLenBase{3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27,
                                              31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258};
inline constexpr std::array<int, 29> kLenExtra{0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2,
                                               2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0};
inline constexpr std::array<int, 30> kDistBase{1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129,
                                               193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097,
                                               6145, 8193, 12289, 16385, 24577};
inline constexpr std::array<int, 30> kDistExtra{0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6,
                                                6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13};

// A literal/length symbol in the fixed Huffman code of RFC 1951.
inline void fixed_symbol(BitWriter& w, int sym) {
  if (sym < 144) {
    w.code(0x30U + static_cast<std::uint32_t>(sym), 8);
  } else if (sym < 256) {
    w.code(0x190U + static_cast<std::uint32_t>(sym - 144), 9);
  } else if (sym < 280) {
    w.code(static_cast<std::uint32_t>(sym - 256), 7);
  } else {
    w.code(0xC0U + static_cast<std::uint32_t>(sym - 280), 8);
  }
}
}  // namespace detail

// Raw deflate stream (RFC 1951): one final block with fixed Huffman codes and greedy LZ77 matching (one hash
// slot per 3 bytes, 32 KiB window). Small and fast; rendered pages are mostly runs, which this compresses well.
inline std::vector<std::uint8_t> deflate(const std::uint8_t* data, std::size_t size) {
  detail::BitWriter w;
  w.bits(1, 1);  // BFINAL
  w.bits(1, 2);  // BTYPE = 01: fixed Huffman
  constexpr std::size_t kWindow = 32768, kMaxMatch = 258, kHashSize = 1U << 15;
  std::vector<std::int64_t> head(kHashSize, -1);
  auto hash = [&](std::size_t i) {
    return ((static_cast<std::uint32_t>(data[i]) << 10) ^ (static_cast<std::uint32_t>(data[i + 1]) << 5) ^
            data[i + 2]) & (kHashSize - 1);
  };
  std::size_t i = 0;
  while (i < size) {
    std::size_t best_len = 0, best_dist = 0;
    if (i + 3 <= size) {
      const std::uint32_t h = hash(i);
      const std::int64_t cand = head[h];
      head[h] = static_cast<std::int64_t>(i);
      if (cand >= 0 && i - static_cast<std::size_t>(cand) <= kWindow) {
        const std::size_t limit = std::min(kMaxMatch, size - i);
        std::size_t len = 0;
        while (len < limit && data[static_cast<std::size_t>(cand) + len] == data[i + len]) ++len;
        if (len >= 3) {
          best_len = len;
          best_dist = i - static_cast<std::size_t>(cand);
        }
      }
    }
    if (best_len >= 3) {
      std::size_t li = detail::kLenBase.size() - 1;
      while (static_cast<std::size_t>(detail::kLenBase[li]) > best_len) --li;
      detail::fixed_symbol(w, 257 + static_cast<int>(li));
      w.bits(static_cast<std::uint32_t>(best_len - static_cast<std::size_t>(detail::kLenBase[li])), detail::kLenExtra[li]);
      std::size_t di = detail::kDistBase.size() - 1;
      while (static_cast<std::size_t>(detail::kDistBase[di]) > best_dist) --di;
      w.code(static_cast<std::uint32_t>(di), 5);
      w.bits(static_cast<std::uint32_t>(best_dist - static_cast<std::size_t>(detail::kDistBase[di])), detail::kDistExtra[di]);
      // Index the skipped positions so later matches can find them.
      for (std::size_t k = 1; k < best_len && i + k + 3 <= size; ++k) head[hash(i + k)] = static_cast<std::int64_t>(i + k);
      i += best_len;
    } else {
      detail::fixed_symbol(w, data[i]);
      ++i;
    }
  }
  detail::fixed_symbol(w, 256);  // end of block
  return w.finish();
}

// Encodes RGBA pixels (`stride` bytes per row) as an 8-bit RGB PNG; the alpha channel is dropped.
inline std::vector<std::uint8_t> encode_rgb(int width, int height, const std::uint8_t* rgba, std::size_t stride) {
  if (width <= 0 || height <= 0 || rgba == nullptr) throw std::invalid_argument("png: empty image");
  if (stride < static_cast<std::size_t>(width) * 4) throw std::invalid_argument("png: stride too small");

  // Raw scanlines, each starting with filter type 0 (None).
  std::vector<std::uint8_t> raw;
  raw.reserve(static_cast<std::size_t>(height) * (1 + static_cast<std::size_t>(width) * 3));
  for (int y = 0; y < height; ++y) {
    raw.push_back(0);
    const std::uint8_t* row = rgba + static_cast<std::size_t>(y) * stride;
    for (int x = 0; x < width; ++x) {
      raw.push_back(row[x * 4]);
      raw.push_back(row[x * 4 + 1]);
      raw.push_back(row[x * 4 + 2]);
    }
  }

  // zlib stream: header, deflate data, Adler-32.
  std::vector<std::uint8_t> z{0x78, 0x01};
  const std::vector<std::uint8_t> packed = deflate(raw.data(), raw.size());
  z.insert(z.end(), packed.begin(), packed.end());
  detail::put32(z, adler32(raw.data(), raw.size()));

  std::vector<std::uint8_t> out{0x89, 'P', 'N', 'G', 0x0D, 0x0A, 0x1A, 0x0A};
  std::vector<std::uint8_t> ihdr;
  detail::put32(ihdr, static_cast<std::uint32_t>(width));
  detail::put32(ihdr, static_cast<std::uint32_t>(height));
  ihdr.insert(ihdr.end(), {8, 2, 0, 0, 0});  // 8 bit, RGB, deflate, no filter method, no interlace
  detail::chunk(out, "IHDR", ihdr);
  detail::chunk(out, "IDAT", z);
  detail::chunk(out, "IEND", {});
  return out;
}

inline std::string base64(const std::uint8_t* data, std::size_t size) {
  static const char* alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
  std::string out;
  out.reserve((size + 2) / 3 * 4);
  for (std::size_t i = 0; i < size; i += 3) {
    const std::uint32_t b0 = data[i];
    const std::uint32_t b1 = i + 1 < size ? data[i + 1] : 0;
    const std::uint32_t b2 = i + 2 < size ? data[i + 2] : 0;
    const std::uint32_t v = (b0 << 16) | (b1 << 8) | b2;
    out += alphabet[(v >> 18) & 63];
    out += alphabet[(v >> 12) & 63];
    out += i + 1 < size ? alphabet[(v >> 6) & 63] : '=';
    out += i + 2 < size ? alphabet[v & 63] : '=';
  }
  return out;
}

inline std::string base64(const std::vector<std::uint8_t>& data) { return base64(data.data(), data.size()); }

}  // namespace dpdf_demo::png
