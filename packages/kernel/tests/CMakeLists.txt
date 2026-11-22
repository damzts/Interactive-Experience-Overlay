find_package(Catch2 3 CONFIG REQUIRED)

add_executable(ieom_tests
  test_bus.cpp
  test_kernel.cpp
  test_scene.cpp
  test_scheduler.cpp
  test_automation.cpp
  test_chat_reactions.cpp
  test_runtime_state.cpp
  test_ambiance.cpp
  test_persona.cpp
  test_config.cpp
  test_sqlite_config_store.cpp
  test_protocol.cpp
)
target_link_libraries(ieom_tests PRIVATE ieom_core ieom_adapters Catch2::Catch2WithMain)

include(Catch)
catch_discover_tests(ieom_tests)
