cmake_minimum_required(VERSION 3.16)
project(app C)

add_executable(app src/main.c)

enable_testing()
add_test(NAME basic COMMAND app)

install(TARGETS app RUNTIME DESTINATION bin)

set(CPACK_PACKAGE_NAME "app")
set(CPACK_PACKAGE_VERSION "0.1.0")
include(CPack)
