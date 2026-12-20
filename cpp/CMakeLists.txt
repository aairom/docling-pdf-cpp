cmake_minimum_required(VERSION 3.20)
project(dpdf_demo VERSION 0.1.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
if(NOT CMAKE_BUILD_TYPE)
  set(CMAKE_BUILD_TYPE Release)
endif()

# ON: also build the demo CLI and the tests that need the installed docling-pdf (scripts/build_lib.sh).
option(DPDF_WITH_LIBRARY "Build the parts that link docling-pdf" ON)

add_compile_options(-Wall -Wextra -Wpedantic -Werror)

# ---- library-independent code: data model, writers, post-processing, HTML, fixtures content ----
add_library(dpdf_core STATIC
  src/structure.cpp
  src/pdfwriter.cpp
  src/fixture_content.cpp
  src/html.cpp
  src/export.cpp)
target_include_directories(dpdf_core PUBLIC include)

enable_testing()

add_executable(test_core tests/test_core.cpp)
target_link_libraries(test_core PRIVATE dpdf_core)
add_test(NAME core COMMAND test_core)

# ---- docling-pdf-linked code ----
if(DPDF_WITH_LIBRARY)
  find_package(DoclingPdf CONFIG REQUIRED)

  add_library(dpdf_app STATIC src/app.cpp)
  target_link_libraries(dpdf_app PUBLIC dpdf_core DoclingPdf::sdk)

  add_executable(dpdf-demo src/main.cpp)
  target_link_libraries(dpdf-demo PRIVATE dpdf_app)

  add_executable(test_library tests/test_library.cpp)
  target_link_libraries(test_library PRIVATE dpdf_app)
  add_test(NAME library COMMAND test_library WORKING_DIRECTORY ${CMAKE_CURRENT_BINARY_DIR})
endif()
