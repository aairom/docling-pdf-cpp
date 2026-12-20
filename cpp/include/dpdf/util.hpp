// Small helpers shared by the CLI: command line parsing, timestamped output names (io-folders convention),
// recursive input discovery and file IO. No docling-pdf types.
#pragma once

#include <algorithm>
#include <cctype>
#include <chrono>
#include <cstdint>
#include <ctime>
#include <filesystem>
#include <fstream>
#include <map>
#include <optional>
#include <stdexcept>
#include <string>
#include <vector>

namespace dpdf_demo::util {

namespace fs = std::filesystem;

// "YYYYmmdd_HHMMSS" in UTC, like the Rust demo (the Rust standard library has no local time zone).
inline std::string timestamp(std::time_t t = std::time(nullptr)) {
  std::tm tm{};
  gmtime_r(&t, &tm);
  char buf[32];
  std::strftime(buf, sizeof buf, "%Y%m%d_%H%M%S", &tm);
  return buf;
}

// output/<ts>_<name>.<ext>; never overwrites: an existing name gets _2, _3, ... before the extension.
inline fs::path output_path(const fs::path& dir, const std::string& ts, const std::string& name,
                            const std::string& ext) {
  fs::create_directories(dir);
  fs::path p = dir / (ts + "_" + name + "." + ext);
  for (int n = 2; fs::exists(p); ++n) p = dir / (ts + "_" + name + "_" + std::to_string(n) + "." + ext);
  return p;
}

inline std::string lower(std::string s) {
  std::transform(s.begin(), s.end(), s.begin(), [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
  return s;
}

inline bool is_pdf(const fs::path& p) { return lower(p.extension().string()) == ".pdf"; }

// Every .pdf below `root`, recursively and sorted. A missing folder gives an empty list.
inline std::vector<fs::path> discover_pdfs(const fs::path& root) {
  std::vector<fs::path> out;
  std::error_code ec;
  if (!fs::is_directory(root, ec)) return out;
  for (fs::recursive_directory_iterator it(root, fs::directory_options::skip_permission_denied, ec), end;
       it != end; it.increment(ec)) {
    if (ec) break;
    if (it->is_regular_file(ec) && is_pdf(it->path())) out.push_back(it->path());
  }
  std::sort(out.begin(), out.end());
  return out;
}

inline std::string read_file(const fs::path& p) {
  std::ifstream in(p, std::ios::binary);
  if (!in) throw std::runtime_error("cannot read " + p.string());
  return std::string(std::istreambuf_iterator<char>(in), {});
}

inline void write_file(const fs::path& p, const std::string& data) {
  if (p.has_parent_path()) fs::create_directories(p.parent_path());
  std::ofstream out(p, std::ios::binary);
  if (!out) throw std::runtime_error("cannot write " + p.string());
  out.write(data.data(), static_cast<std::streamsize>(data.size()));
  if (!out) throw std::runtime_error("write failed: " + p.string());
}

inline void write_file(const fs::path& p, const std::vector<std::uint8_t>& data) {
  write_file(p, std::string(data.begin(), data.end()));
}

// `dpdf-demo <command> [positional...] [--key value | --flag]`.
struct Args {
  std::string command;
  std::vector<std::string> positional;
  std::map<std::string, std::string> options;

  bool has(const std::string& k) const { return options.count(k) != 0; }
  std::string get(const std::string& k, const std::string& fallback = "") const {
    const auto it = options.find(k);
    return it == options.end() ? fallback : it->second;
  }
  // Throws std::invalid_argument for a value that is not a number.
  double number(const std::string& k, double fallback) const {
    const auto it = options.find(k);
    if (it == options.end()) return fallback;
    std::size_t used = 0;
    double v = 0;
    try {
      v = std::stod(it->second, &used);
    } catch (const std::exception&) {
      used = 0;
    }
    if (used == 0 || used != it->second.size()) throw std::invalid_argument("--" + k + " needs a number, got '" + it->second + "'");
    return v;
  }
};

// An option followed by a value that does not start with "--" takes it; otherwise it is a flag ("true").
inline Args parse_args(int argc, const char* const* argv) {
  Args a;
  for (int i = 1; i < argc; ++i) {
    const std::string tok = argv[i];
    if (tok.rfind("--", 0) == 0 && tok.size() > 2) {
      const std::string key = tok.substr(2);
      const auto eq = key.find('=');
      if (eq != std::string::npos) {
        a.options[key.substr(0, eq)] = key.substr(eq + 1);
      } else if (i + 1 < argc && std::string(argv[i + 1]).rfind("--", 0) != 0) {
        a.options[key] = argv[++i];
      } else {
        a.options[key] = "true";
      }
    } else if (a.command.empty()) {
      a.command = tok;
    } else {
      a.positional.push_back(tok);
    }
  }
  return a;
}

// Environment variable or fallback.
inline std::string env_or(const char* name, const std::string& fallback) {
  const char* v = std::getenv(name);
  return (v != nullptr && *v != '\0') ? std::string(v) : fallback;
}

}  // namespace dpdf_demo::util
