cmake_minimum_required(VERSION 3.16)
project(demo C)

find_package(Python3 REQUIRED COMPONENTS Interpreter Development)

execute_process(
    COMMAND "${Python3_EXECUTABLE}" -c "import sysconfig; print(sysconfig.get_config_var('EXT_SUFFIX'))"
    OUTPUT_VARIABLE PY_EXT_SUFFIX
    OUTPUT_STRIP_TRAILING_WHITESPACE
)

add_library(demo MODULE src/demo.c)
target_include_directories(demo PRIVATE ${Python3_INCLUDE_DIRS})
set_target_properties(demo PROPERTIES PREFIX "" SUFFIX "${PY_EXT_SUFFIX}")

enable_testing()
add_test(NAME import COMMAND ${Python3_EXECUTABLE} -c "import sys; sys.path.insert(0, 'build'); import demo; assert demo.hello() == 42")

install(TARGETS demo LIBRARY DESTINATION .)

set(CPACK_PACKAGE_NAME "demo")
set(CPACK_PACKAGE_VERSION "0.1.0")
include(CPack)
