#pragma once

#include "core/bus.h"
#include "core/settings.h"

#include <nlohmann/json.hpp>

#include <functional>
#include <memory>
#include <string>

// Pimpl: Impl is owned via std::shared_ptr (not unique_ptr) because the async
// Boost.Beast handlers registered from run() need to keep it alive past the
// scope of any single call — see ws_http_server.cpp.

namespace ieom {

// The sole driving adapter that talks to clients. Hides Boost.Beast entirely
// behind this facade — nothing else in the kernel ever sees a Beast type.
//
// Serves the overlay/admin static builds over HTTP, exposes GET /api/health,
// and speaks the fresh WS protocol (see docs/protocol.md) on GET /ws:
//   - cmd:* handlers are fire-and-forget.
//   - q:* handlers return JSON synchronously (throw to produce an `err`).
//   - every bus event allowlisted by protocol::is_public_signal is forwarded
//     to all clients as `ev:<event>` automatically — register nothing for it.
//   - send_signal() lets the composition root push `sig:*` lifecycle signals
//     (scene state, config, overlay ownership, ...) explicitly.
//
// Enforces the single-overlay-slot invariant: a second `role=overlay`
// connection is rejected with `sig:overlay.rejected` and closed.
class WsHttpServer {
  public:
    using CommandHandler = std::function<void(const nlohmann::json& payload)>;
    using QueryHandler   = std::function<nlohmann::json(const nlohmann::json& payload)>;

    WsHttpServer(Settings settings, Bus& bus);
    ~WsHttpServer();

    WsHttpServer(const WsHttpServer&)            = delete;
    WsHttpServer& operator=(const WsHttpServer&) = delete;

    void on_command(std::string type, CommandHandler handler);
    void on_query(std::string type, QueryHandler handler);

    // Runs the IO loop on the calling thread. Blocks until stop() runs (also
    // stops gracefully on SIGINT/SIGTERM). Call once.
    void run();

    // Stops the IO loop; safe to call from a bus/command handler (posted).
    void stop();

    // Broadcast a `sig:*` (or any bare, non-correlated) message to every
    // connected client.
    void send_signal(const std::string& type, nlohmann::json data = nlohmann::json::object());

    // Opaque — defined only in ws_http_server.cpp. Public so the free-standing
    // session/listener classes there (not members of WsHttpServer) can name
    // the type; its definition stays invisible to every other translation unit.
    struct Impl;

  private:
    std::shared_ptr<Impl> impl_;
};

}  // namespace ieom
