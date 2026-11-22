#include "adapters/sqlite/sqlite_config_store.h"

#include <catch2/catch_test_macros.hpp>

#include <chrono>
#include <filesystem>
#include <string>

using ieom::Config;
using ieom::SqliteConfigStore;

namespace {

// A unique temp db path for a test; cleaned up by TempDb's destructor.
struct TempDb {
    std::filesystem::path path;
    TempDb() {
        const auto ns = std::chrono::high_resolution_clock::now().time_since_epoch().count();
        path = std::filesystem::temp_directory_path() / ("ieom_cfg_" + std::to_string(ns) + ".db");
    }
    ~TempDb() {
        std::error_code ec;
        std::filesystem::remove(path, ec);
        std::filesystem::remove(std::filesystem::path(path.string() + "-wal"), ec);
        std::filesystem::remove(std::filesystem::path(path.string() + "-shm"), ec);
    }
    std::string str() const { return path.string(); }
};

}  // namespace

TEST_CASE("fresh in-memory store is empty", "[sqlite]") {
    SqliteConfigStore store(":memory:");
    REQUIRE(store.is_empty());
    REQUIRE(store.load().root().empty());
}

TEST_CASE("save_section round-trips within one connection", "[sqlite]") {
    SqliteConfigStore store(":memory:");
    store.save_section("persona", {{"enabled", true}, {"maxChars", 150}});

    REQUIRE_FALSE(store.is_empty());
    const Config cfg = store.load();
    REQUIRE(cfg.section("persona").at("enabled") == true);
    REQUIRE(cfg.section("persona").at("maxChars") == 150);
}

TEST_CASE("upsert replaces an existing section", "[sqlite]") {
    SqliteConfigStore store(":memory:");
    store.save_section("audio", {{"volume", 0.5}});
    store.save_section("audio", {{"volume", 0.9}});
    REQUIRE(store.load().section("audio").at("volume") == 0.9);
}

TEST_CASE("data persists across store instances on disk", "[sqlite]") {
    TempDb db;
    {
        SqliteConfigStore store(db.str());
        Config cfg(nlohmann::json{
            {"persona", {{"enabled", true}}},
            {"scenes", nlohmann::json::array({{{"id", "DESKTOP"}}})},
        });
        store.save(cfg);
    }
    {
        SqliteConfigStore store(db.str());
        REQUIRE_FALSE(store.is_empty());
        const Config cfg = store.load();
        REQUIRE(cfg.section("persona").at("enabled") == true);
        REQUIRE(cfg.section("scenes").at(0).at("id") == "DESKTOP");
    }
}

TEST_CASE("seed_if_empty only seeds a fresh store", "[sqlite]") {
    SqliteConfigStore store(":memory:");
    const Config defaults(nlohmann::json{{"persona", {{"enabled", false}}}});

    REQUIRE(ieom::seed_if_empty(store, defaults));            // seeds
    REQUIRE(store.load().section("persona").at("enabled") == false);

    store.save_section("persona", {{"enabled", true}});      // user change
    REQUIRE_FALSE(ieom::seed_if_empty(store, defaults));     // does not clobber
    REQUIRE(store.load().section("persona").at("enabled") == true);
}

TEST_CASE("save() persists every top-level section", "[sqlite]") {
    SqliteConfigStore store(":memory:");
    store.save(Config(nlohmann::json{{"a", 1}, {"b", 2}, {"c", {{"nested", true}}}}));
    const Config cfg = store.load();
    REQUIRE(cfg.section("a") == 1);
    REQUIRE(cfg.section("b") == 2);
    REQUIRE(cfg.section("c").at("nested") == true);
}
