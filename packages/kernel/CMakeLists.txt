cmake_minimum_required(VERSION 3.21)
if(POLICY CMP0167)
  cmake_policy(SET CMP0167 NEW)  # use upstream BoostConfig.cmake, not the removed FindBoost module
endif()
project(ieom_kernel LANGUAGES CXX VERSION 0.1.0)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

# We use plain headers, not C++20 `import` modules — skip the module scan pass.
set(CMAKE_CXX_SCAN_FOR_MODULES OFF)

if(MSVC)
  add_compile_options(/W4 /permissive- /utf-8 /EHsc /bigobj)
  add_compile_definitions(_CRT_SECURE_NO_WARNINGS NOMINMAX WIN32_LEAN_AND_MEAN)
endif()

# ── Dependencies (vcpkg manifest) ────────────────────────────────────
find_package(spdlog CONFIG REQUIRED)
find_package(nlohmann_json CONFIG REQUIRED)
find_package(unofficial-sqlite3 CONFIG REQUIRED)
find_package(Boost REQUIRED COMPONENTS system)

if(WIN32)
  add_compile_definitions(_WIN32_WINNT=0x0A00)  # Windows 10+, required by Asio
endif()

# ── Domain core (pure, no I/O) — grows in Phase 1 ────────────────────
# Kept as a static lib so both the executable and the test target link it.
add_library(ieom_core STATIC
  src/core/settings.cpp
  src/core/bus.cpp
  src/core/kernel.cpp
  src/core/scene.cpp
  src/core/scheduler.cpp
  src/core/automation.cpp
  src/core/chat_reactions.cpp
  src/core/runtime_state.cpp
  src/core/ambiance.cpp
  src/core/persona.cpp
  src/core/config.cpp
  src/protocol/envelope.cpp
  src/protocol/public_signals.cpp
)
target_include_directories(ieom_core PUBLIC src)
target_link_libraries(ieom_core
  PUBLIC  nlohmann_json::nlohmann_json
  PRIVATE spdlog::spdlog
)

# ── Adapters (driven/driving; depend on core + external libs) ────────
add_library(ieom_adapters STATIC
  src/adapters/sqlite/sqlite_config_store.cpp
  src/adapters/transport/ws_http_server.cpp
)
target_link_libraries(ieom_adapters
  PUBLIC  ieom_core
  PRIVATE unofficial::sqlite3::sqlite3 spdlog::spdlog Boost::system
)
target_include_directories(ieom_adapters PRIVATE ${Boost_INCLUDE_DIRS})

# ── Kernel executable (composition root) ─────────────────────────────
add_executable(ieom_kernel
  src/main.cpp
)
target_link_libraries(ieom_kernel PRIVATE ieom_adapters ieom_core spdlog::spdlog)

# ── Tests (enabled in Phase 1) ───────────────────────────────────────
option(IEOM_BUILD_TESTS "Build unit tests" OFF)
if(IEOM_BUILD_TESTS AND EXISTS "${CMAKE_CURRENT_SOURCE_DIR}/tests/CMakeLists.txt")
  enable_testing()
  add_subdirectory(tests)
endif()
