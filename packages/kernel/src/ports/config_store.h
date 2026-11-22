#pragma once

#include "core/config.h"

#include <nlohmann/json.hpp>

#include <string>

namespace ieom {

// Driven port for config persistence. The core depends only on this interface;
// adapters (SQLite today, anything else later) implement it. Persistence is
// per-section (matching the TS kernel's per-section write model) so a partial
// update writes only the changed section.
class ConfigStore {
  public:
    virtual ~ConfigStore() = default;

    // Assemble the full AppConfig from storage (empty Config if nothing stored).
    virtual Config load() = 0;

    // Persist one top-level section (upsert).
    virtual void save_section(const std::string& section, const nlohmann::json& value) = 0;

    // Persist every top-level section of `cfg`.
    virtual void save(const Config& cfg) = 0;
};

// Seed `defaults` into the store only when it holds no sections yet (fresh
// install). Returns true if it seeded. The composition root supplies the
// default AppConfig so the store stays content-agnostic.
inline bool seed_if_empty(ConfigStore& store, const Config& defaults) {
    if (!store.load().root().empty()) return false;
    store.save(defaults);
    return true;
}

}  // namespace ieom
