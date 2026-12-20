// A tiny assert-based test harness (no external dependency). Each TEST registers itself; main() runs all
// of them, prints failures with file and line, and returns non-zero when any check failed.
#pragma once

#include <cmath>
#include <functional>
#include <iostream>
#include <string>
#include <vector>

namespace dpdf_test {

struct Case {
  std::string name;
  std::function<void()> fn;
};

inline std::vector<Case>& registry() {
  static std::vector<Case> cases;
  return cases;
}

inline int& failures() {
  static int n = 0;
  return n;
}

struct Registrar {
  Registrar(std::string name, std::function<void()> fn) { registry().push_back({std::move(name), std::move(fn)}); }
};

inline int run_all() {
  int passed = 0;
  for (const Case& c : registry()) {
    const int before = failures();
    try {
      c.fn();
    } catch (const std::exception& e) {
      std::cerr << "  EXCEPTION in " << c.name << ": " << e.what() << "\n";
      ++failures();
    }
    if (failures() == before) {
      ++passed;
      std::cout << "  ok   - " << c.name << "\n";
    } else {
      std::cout << "  FAIL - " << c.name << "\n";
    }
  }
  std::cout << passed << "/" << registry().size() << " tests passed\n";
  return failures() == 0 ? 0 : 1;
}

}  // namespace dpdf_test

#define DPDF_CONCAT_(a, b) a##b
#define DPDF_CONCAT(a, b) DPDF_CONCAT_(a, b)
#define TEST(name)                                                                      \
  static void DPDF_CONCAT(test_fn_, __LINE__)();                                        \
  static dpdf_test::Registrar DPDF_CONCAT(test_reg_, __LINE__)(name, DPDF_CONCAT(test_fn_, __LINE__)); \
  static void DPDF_CONCAT(test_fn_, __LINE__)()

#define CHECK(cond)                                                                      \
  do {                                                                                   \
    if (!(cond)) {                                                                       \
      std::cerr << __FILE__ << ":" << __LINE__ << ": CHECK failed: " #cond "\n";         \
      ++dpdf_test::failures();                                                           \
    }                                                                                    \
  } while (0)

#define CHECK_EQ(a, b)                                                                   \
  do {                                                                                   \
    const auto va_ = (a);                                                                \
    const auto vb_ = (b);                                                                \
    if (!(va_ == vb_)) {                                                                 \
      std::cerr << __FILE__ << ":" << __LINE__ << ": CHECK_EQ failed: " #a " == " #b "\n"; \
      std::cerr << "    left:  " << va_ << "\n    right: " << vb_ << "\n";                \
      ++dpdf_test::failures();                                                           \
    }                                                                                    \
  } while (0)

#define CHECK_NEAR(a, b, tol) CHECK(std::fabs((a) - (b)) <= (tol))

#define CHECK_THROWS(expr)                                                               \
  do {                                                                                   \
    bool thrown_ = false;                                                                \
    try {                                                                                \
      (void)(expr);                                                                      \
    } catch (...) {                                                                      \
      thrown_ = true;                                                                    \
    }                                                                                    \
    if (!thrown_) {                                                                      \
      std::cerr << __FILE__ << ":" << __LINE__ << ": expected an exception: " #expr "\n"; \
      ++dpdf_test::failures();                                                           \
    }                                                                                    \
  } while (0)
