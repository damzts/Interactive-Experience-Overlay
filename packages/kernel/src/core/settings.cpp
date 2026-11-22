#include "core/settings.h"

#include <cstdlib>

namespace ieom {

namespace {

// Returns the env var value, or the provided fallback when unset/empty.
std::string env_or(const char* name, const std::string& fallback) {
    const char* v = std::getenv(name);
    if (v == nullptr || v[0] == '\0') return fallback;
    return std::string(v);
}

std::uint16_t env_u16(const char* name, std::uint16_t fallback) {
    const char* v = std::getenv(name);
    if (v == nullptr || v[0] == '\0') return fallback;
    const long parsed = std::strtol(v, nullptr, 10);
    if (parsed <= 0 || parsed > 65535) return fallback;
    return static_cast<std::uint16_t>(parsed);
}

}  // namespace

Settings Settings::load_from_env() {
    Settings s;
    s.port        = env_u16("IEOM_PORT", s.port);
    s.host        = env_or("IEOM_HOST", s.host);
    s.db_path     = env_or("IEOM_DB_PATH", s.db_path);
    s.assets_dir  = env_or("IEOM_ASSETS_DIR", s.assets_dir);
    s.overlay_dir = env_or("IEOM_OVERLAY_DIR", s.overlay_dir);
    s.admin_dir   = env_or("IEOM_ADMIN_DIR", s.admin_dir);
    s.admin_token = env_or("IEOM_ADMIN_TOKEN", s.admin_token);
    s.log_level   = env_or("IEOM_LOG_LEVEL", s.log_level);
    return s;
}

}  // namespace ieom
