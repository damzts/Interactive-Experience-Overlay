#pragma once

#include <cstdint>
#include <string>

namespace ieom {

// Process-wide configuration, resolved ONCE at the composition root.
//
// This is the only place environment variables are read. Nothing in the
// domain core or the adapters reaches for std::getenv — they receive a
// Settings (or a narrower slice of it) by injection. This kills the
// "process.env read everywhere" pattern the TS kernel had.
struct Settings {
    std::uint16_t port = 3000;              // HTTP + WS bind port
    std::string   host = "0.0.0.0";

    std::string   db_path     = "data/ieom.db";
    std::string   assets_dir  = "assets";
    std::string   overlay_dir = "packages/overlay/dist";
    std::string   admin_dir   = "packages/admin/dist";

    // Empty => permissive local mode (no auth). Non-empty => bearer token
    // required on admin HTTP + WS connections. Replaces the whole google/jwt stack.
    std::string   admin_token;

    std::string   log_level = "info";       // trace|debug|info|warn|error

    // Build a Settings from environment variables, falling back to the
    // defaults above. Recognised vars: IEOM_PORT, IEOM_HOST, IEOM_DB_PATH,
    // IEOM_ASSETS_DIR, IEOM_OVERLAY_DIR, IEOM_ADMIN_DIR, IEOM_ADMIN_TOKEN,
    // IEOM_LOG_LEVEL.
    static Settings load_from_env();
};

}  // namespace ieom
