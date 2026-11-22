#pragma once

#include "ports/config_store.h"

#include <string>

struct sqlite3;  // forward-declared; keeps <sqlite3.h> out of the public header

namespace ieom {

// SQLite-backed ConfigStore. Each top-level AppConfig section is one row in a
// single `config_store(key, value)` table, value = the section's JSON text.
// This deliberately collapses the TS kernel's ~30 dedicated tables into one
// JSON-per-section store — far simpler and enough for the engine's needs.
class SqliteConfigStore : public ConfigStore {
  public:
    // Opens (creating if needed) the database at `db_path`. Use ":memory:" for
    // an ephemeral store. Throws std::runtime_error on failure.
    explicit SqliteConfigStore(const std::string& db_path);
    ~SqliteConfigStore() override;

    SqliteConfigStore(const SqliteConfigStore&)            = delete;
    SqliteConfigStore& operator=(const SqliteConfigStore&) = delete;

    Config load() override;
    void   save_section(const std::string& section, const nlohmann::json& value) override;
    void   save(const Config& cfg) override;

    // True when no sections are stored yet (fresh database).
    bool is_empty();

  private:
    void exec(const char* sql);

    sqlite3* db_ = nullptr;
};

}  // namespace ieom
