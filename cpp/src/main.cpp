#include <iostream>

#include "dpdf/app.hpp"

int main(int argc, char** argv) {
  return dpdf_demo::run_cli(argc, argv, std::cout, std::cerr);
}
