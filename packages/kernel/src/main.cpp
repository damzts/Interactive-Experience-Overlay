// IEOM kernel — composition root.
//
// Wires ports -> adapters, registers integrations, boots the Kernel
// (topological order), and starts the transport server. Deliberately thin:
// all real logic lives in core/ (pure) and adapters/ (I/O).

#include "adapters/sqlite/sqlite_config_store.h"
#include "adapters/transport/ws_http_server.h"
#include "core/kernel.h"
#include "core/runtime_state.h"
#include "core/scene.h"
#include "core/settings.h"
#include "ports/config_store.h"

#include <spdlog/spdlog.h>

#include <filesystem>
#include <memory>

using namespace ieom;

namespace {

spdlog::level::level_enum parse_level(const std::string& s) {
    if (s == "trace") return spdlog::level::trace;
    if (s == "debug") return spdlog::level::debug;
    if (s == "warn")  return spdlog::level::warn;
    if (s == "error") return spdlog::level::err;
    return spdlog::level::info;
}

// Minimal fresh-install defaults. Grows as Phase 5 integrations land; for now
// just enough shape for the sections the core already parses.
Config default_config() {
    return Config(nlohmann::json{
        {"persona", {{"enabled", false}, {"cooldownMs", 0}, {"triggerMode", "command"},
                     {"triggerValue", ""}, {"chance", 0.0}, {"maxChars", 200},
                     {"eventLines", nlohmann::json::array()}}},
        {"sourceEvents", nlohmann::json::array()},
        {"automationRules", nlohmann::json::array()},
        {"chatReactions", nlohmann::json::array()},
    });
}

}  // namespace

int main() {
  try {
    const Settings settings = Settings::load_from_env();

    spdlog::set_pattern("[%H:%M:%S.%e] [%^%l%$] %v");
    spdlog::set_level(parse_level(settings.log_level));
    spdlog::info("IEOM kernel v0.1.0 (C++ / ports & adapters)");

    // ── Persistence ──────────────────────────────────────────────────
    // Parent directories (e.g. "data/") are the caller's filesystem layout,
    // not something sqlite3_open creates on its own.
    if (const auto parent = std::filesystem::path(settings.db_path).parent_path(); !parent.empty()) {
        std::filesystem::create_directories(parent);
    }
    SqliteConfigStore store(settings.db_path);
    seed_if_empty(store, default_config());
    Config config = store.load();

    // ── Kernel + core integrations ──────────────────────────────────
    Kernel kernel;
    auto scene   = std::make_shared<SceneManager>(kernel.bus());
    auto runtime = std::make_shared<RuntimeStateStore>();
    kernel.register_integration(scene);
    kernel.register_integration(runtime);
    kernel.boot();

    // ── Transport ────────────────────────────────────────────────────
    WsHttpServer server(settings, kernel.bus());

    // Translate core bus events into wire-protocol lifecycle signals (sig:*).
    // The generic ev:* forwarder (public-signal allowlist) handles domain
    // events on its own — only these bespoke lifecycle signals need wiring.
    kernel.bus().on("scene:changed", [&](const nlohmann::json& p) {
        runtime->set_current_scene(p.at("to").get<std::string>());
        runtime->set_transition_in_progress(false);
        server.send_signal("sig:state", {{"state", p.at("to")}, {"previousState", p.at("from")}});
    });
    kernel.bus().on("transition:start", [&](const nlohmann::json& p) {
        runtime->set_transition_in_progress(true);
        server.send_signal("sig:transition", p);
    });
    kernel.bus().on("overlay:trigger", [&](const nlohmann::json& p) {
        server.send_signal("sig:overlay.trigger", p);
    });

    // ── Commands ─────────────────────────────────────────────────────
    server.on_command("cmd:scene.change", [&](const nlohmann::json& d) {
        const auto target = d.value("state", std::string{});
        if (const auto res = scene->transition(target); !res.ok) {
            spdlog::warn("[cmd] scene.change '{}' rejected: {}", target, res.error);
        }
    });
    server.on_command("cmd:panic", [&](const nlohmann::json&) {
        // force_state() emits scene:changed; the subscriber above updates
        // runtime state and broadcasts sig:state — nothing else needed here.
        scene->force_state(state::Desktop);
    });
    server.on_command("cmd:widget.toggle", [&](const nlohmann::json& d) {
        const auto widget_id = d.value("widgetId", std::string{});
        if (widget_id.empty()) return;
        runtime->toggle_widget(widget_id);
        server.send_signal("sig:widget.toggle", {{"widgetId", widget_id}});
    });
    server.on_command("cmd:overlay.trigger", [&](const nlohmann::json& d) { scene->trigger_overlay(d); });
    server.on_command("cmd:config.patch", [&](const nlohmann::json& d) {
        config.apply_patch(d);
        for (auto it = d.begin(); it != d.end(); ++it) store.save_section(it.key(), it.value());
        server.send_signal("sig:config.patch", d);
    });

    // ── Queries ──────────────────────────────────────────────────────
    server.on_query("q:sync", [&](const nlohmann::json&) -> nlohmann::json {
        return {{"state", runtime->current_scene()}, {"config", config.root()}, {"desktop", runtime->snapshot()}};
    });

    spdlog::info("  db          : {}", settings.db_path);
    spdlog::info("  overlay dir : {}", settings.overlay_dir);
    spdlog::info("  admin dir   : {}", settings.admin_dir);
    spdlog::info("  auth        : {}", settings.admin_token.empty() ? "permissive (no token)" : "bearer token");

    server.run();  // blocks until SIGINT/SIGTERM or stop()

    kernel.shutdown();
    spdlog::info("[kernel] shutdown complete");
    return 0;
  } catch (const std::exception& e) {
    spdlog::error("[kernel] fatal startup error: {}", e.what());
    return 1;
  }
}
