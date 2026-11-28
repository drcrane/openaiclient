cmake_minimum_required(VERSION 3.16)

project(main_generate)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_EXPORT_COMPILE_COMMANDS ON)

find_package( PkgConfig REQUIRED )
pkg_check_modules( SQLITE3 REQUIRED sqlite3>=3.22 )
pkg_check_modules( CURL REQUIRED libcurl>=8.12.1 )
pkg_check_modules( OPENSSL REQUIRED libssl>=1.0.0 )
pkg_check_modules( JSONC REQUIRED json-c>=0.18 )

add_executable(sse_client sse_client.c)
target_link_libraries(sse_client PRIVATE curl json-c)

if (IS_DIRECTORY ../llama.cpp)
add_executable(main_generate main_generate.cpp)

target_include_directories(main_generate PRIVATE
    ../llama.cpp/include
    ../llama.cpp/ggml/include
)

target_link_directories(main_generate PRIVATE
    ../llama.cpp/build/bin
)

target_link_libraries(main_generate PRIVATE
    llama
    ggml
    ggml-base
)
endif()

