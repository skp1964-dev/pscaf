cmake_minimum_required(VERSION 3.16)
project(demo CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

add_executable(demo src/main.cpp)

enable_testing()
add_test(NAME basic COMMAND demo)

install(TARGETS demo RUNTIME DESTINATION bin)

set(CPACK_PACKAGE_NAME "demo")
set(CPACK_PACKAGE_VERSION "0.1.0")
include(CPack)
