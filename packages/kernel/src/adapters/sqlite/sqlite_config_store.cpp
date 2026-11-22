#include "adapters/sqlite/sqlite_config_store.h"

#include <sqlite3.h>

#include <stdexcept>
#include <string>

namespace ieom {

namespace {

// RAII wrapper for a prepared statement.
class Stmt {
  public:
    Stmt(sqlite3* db, const char* sql) {
        if (sqlite3_prepare_v2(db, sql, -1, &stmt_, nullptr) != SQLITE_OK) {
            throw std::runtime_error(std::string("[sqlite] prepare failed: ") + sqlite3_errmsg(db));
        }
    }
    ~Stmt() { sqlite3_finalize(stmt_); }
    Stmt(const Stmt&) = delete;
    Stmt& operator=(const Stmt&) = delete;

    void bind_text(int i, const std::string& v) {
        sqlite3_bind_text(stmt_, i, v.c_str(), static_cast<int>(v.size()), SQLITE_TRANSIENT);
    }
    int  step() { return sqlite3_step(stmt_); }
    std::string column_text(int i) {
        const auto* p = reinterpret_cast<const char*>(sqlite3_column_text(stmt_, i));
        return p ? std::string(p) : std::string{};
    }
    sqlite3_stmt* raw() { return stmt_; }

  private:
    sqlite3_stmt* stmt_ = nullptr;
};

}  // namespace

SqliteConfigStore::SqliteConfigStore(const std::string& db_path) {
    if (sqlite3_open(db_path.c_str(), &db_) != SQLITE_OK) {
        const std::string msg = db_ ? sqlite3_errmsg(db_) : "out of memory";
        sqlite3_close(db_);
        db_ = nullptr;
        throw std::runtime_error("[sqlite] cannot open '" + db_path + "': " + msg);
    }
    exec("PRAGMA journal_mode=WAL;");
    exec("PRAGMA foreign_keys=ON;");
    exec("CREATE TABLE IF NOT EXISTS config_store (key TEXT PRIMARY KEY, value TEXT NOT NULL);");
}

SqliteConfigStore::~SqliteConfigStore() {
    if (db_ != nullptr) sqlite3_close(db_);
}

void SqliteConfigStore::exec(const char* sql) {
    char* err = nullptr;
    if (sqlite3_exec(db_, sql, nullptr, nullptr, &err) != SQLITE_OK) {
        const std::string msg = err ? err : "unknown error";
        sqlite3_free(err);
        throw std::runtime_error(std::string("[sqlite] exec failed: ") + msg);
    }
}

Config SqliteConfigStore::load() {
    nlohmann::json root = nlohmann::json::object();
    Stmt stmt(db_, "SELECT key, value FROM config_store;");
    while (stmt.step() == SQLITE_ROW) {
        const std::string key = stmt.column_text(0);
        const std::string val = stmt.column_text(1);
        root[key] = nlohmann::json::parse(val, nullptr, /*allow_exceptions=*/false);
        if (root[key].is_discarded()) root[key] = nlohmann::json(nullptr);  // tolerate bad rows
    }
    return Config(std::move(root));
}

void SqliteConfigStore::save_section(const std::string& section, const nlohmann::json& value) {
    Stmt stmt(db_,
              "INSERT INTO config_store (key, value) VALUES (?1, ?2) "
              "ON CONFLICT(key) DO UPDATE SET value = excluded.value;");
    stmt.bind_text(1, section);
    stmt.bind_text(2, value.dump());
    if (stmt.step() != SQLITE_DONE) {
        throw std::runtime_error(std::string("[sqlite] save_section failed: ") + sqlite3_errmsg(db_));
    }
}

void SqliteConfigStore::save(const Config& cfg) {
    exec("BEGIN;");
    try {
        for (auto it = cfg.root().begin(); it != cfg.root().end(); ++it) {
            save_section(it.key(), it.value());
        }
    } catch (...) {
        exec("ROLLBACK;");
        throw;
    }
    exec("COMMIT;");
}

bool SqliteConfigStore::is_empty() {
    Stmt stmt(db_, "SELECT COUNT(*) FROM config_store;");
    return stmt.step() == SQLITE_ROW && sqlite3_column_int(stmt.raw(), 0) == 0;
}

}  // namespace ieom
