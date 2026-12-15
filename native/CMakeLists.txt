cmake_minimum_required(VERSION 3.20)
project(NumericLuau LANGUAGES C CXX)
set(LUAU_BUILD_CLI OFF CACHE BOOL "")
set(LUAU_BUILD_TESTS OFF CACHE BOOL "")
set(LUAU_DIR "${CMAKE_CURRENT_SOURCE_DIR}/../target/native-suite" CACHE PATH "Luau 0.750 sources")
add_subdirectory("${LUAU_DIR}" luau EXCLUDE_FROM_ALL)
set(SCRIPT "" CACHE FILEPATH "Trusted Luau source")
set(OBFUSCATOR "${CMAKE_CURRENT_SOURCE_DIR}/../target/windows/luau_obfuscator.exe" CACHE FILEPATH "Rust CLI")
if(NOT EXISTS "${SCRIPT}")
    message(FATAL_ERROR "Set SCRIPT to a Luau source file")
endif()
add_custom_command(OUTPUT program.inc
    COMMAND "${OBFUSCATOR}" "${SCRIPT}" "${CMAKE_CURRENT_BINARY_DIR}/program.inc" --bytecode-numbers
    DEPENDS "${SCRIPT}" "${OBFUSCATOR}" "${CMAKE_CURRENT_BINARY_DIR}/CMakeCache.txt"
    VERBATIM)
add_executable(luau_program main.cpp program.inc)
target_include_directories(luau_program PRIVATE "${CMAKE_CURRENT_BINARY_DIR}")
target_link_libraries(luau_program PRIVATE Luau.CodeGen Luau.VM)
target_compile_features(luau_program PRIVATE cxx_std_17)
