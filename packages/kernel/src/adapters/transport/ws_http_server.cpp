#include "adapters/transport/ws_http_server.h"

#include "protocol/envelope.h"
#include "protocol/public_signals.h"

#include <spdlog/spdlog.h>

#include <boost/asio/dispatch.hpp>
#include <boost/asio/ip/tcp.hpp>
#include <boost/asio/signal_set.hpp>
#include <boost/asio/strand.hpp>
#include <boost/beast/core.hpp>
#include <boost/beast/http.hpp>
#include <boost/beast/websocket.hpp>

#include <deque>
#include <filesystem>
#include <fstream>
#include <memory>
#include <sstream>
#include <unordered_map>
#include <unordered_set>

namespace ieom {

namespace beast     = boost::beast;
namespace http      = beast::http;
namespace websocket = beast::websocket;
namespace net       = boost::asio;
using     tcp       = net::ip::tcp;

namespace {

// ── Small, self-contained HTTP/static-file helpers ─────────────────────

std::string_view mime_type(const std::filesystem::path& path) {
    const std::string ext = path.extension().string();
    auto eq = [&](const char* s) {
        return ext.size() == std::char_traits<char>::length(s) &&
               std::equal(ext.begin(), ext.end(), s, [](char a, char b) {
                   return std::tolower(static_cast<unsigned char>(a)) == b;
               });
    };
    if (eq(".html")) return "text/html";
    if (eq(".css")) return "text/css";
    if (eq(".js") || eq(".mjs")) return "application/javascript";
    if (eq(".json")) return "application/json";
    if (eq(".png")) return "image/png";
    if (eq(".jpg") || eq(".jpeg")) return "image/jpeg";
    if (eq(".gif")) return "image/gif";
    if (eq(".svg")) return "image/svg+xml";
    if (eq(".webp")) return "image/webp";
    if (eq(".ico")) return "image/x-icon";
    if (eq(".woff")) return "font/woff";
    if (eq(".woff2")) return "font/woff2";
    if (eq(".wasm")) return "application/wasm";
    if (eq(".mp4")) return "video/mp4";
    if (eq(".webm")) return "video/webm";
    if (eq(".mp3")) return "audio/mpeg";
    if (eq(".wav")) return "audio/wav";
    return "application/octet-stream";
}

// Joins `root` with a URL path, rejecting any ".." component (path traversal).
// Returns an empty path on rejection.
std::filesystem::path safe_join(const std::filesystem::path& root, std::string_view url_path) {
    while (!url_path.empty() && url_path.front() == '/') url_path.remove_prefix(1);
    std::filesystem::path rel(url_path);
    for (const auto& part : rel) {
        if (part == "..") return {};
    }
    return root / rel;
}

// Splits "path?a=1&b=2" into { "/path", {a:"1", b:"2"} }. No percent-decoding —
// the protocol only needs plain-token role/token values.
struct ParsedTarget {
    std::string                                path;
    std::unordered_map<std::string, std::string> query;
};

ParsedTarget parse_target(std::string_view target) {
    ParsedTarget out;
    const auto qpos = target.find('?');
    out.path = std::string(qpos == std::string_view::npos ? target : target.substr(0, qpos));
    if (qpos == std::string_view::npos) return out;

    std::string_view qs = target.substr(qpos + 1);
    while (!qs.empty()) {
        const auto amp = qs.find('&');
        std::string_view pair = qs.substr(0, amp);
        const auto eq = pair.find('=');
        if (eq != std::string_view::npos) {
            out.query.emplace(std::string(pair.substr(0, eq)), std::string(pair.substr(eq + 1)));
        } else if (!pair.empty()) {
            out.query.emplace(std::string(pair), std::string{});
        }
        if (amp == std::string_view::npos) break;
        qs.remove_prefix(amp + 1);
    }
    return out;
}

}  // namespace

// ── Impl ─────────────────────────────────────────────────────────────────

struct WsHttpServer::Impl {
    Settings                                       settings;
    Bus&                                            bus;
    net::io_context                                 ioc{1};
    net::signal_set                                 signals{ioc, SIGINT, SIGTERM};
    Bus::Subscription                               bus_sub = 0;

    std::unordered_map<std::string, CommandHandler> commands;
    std::unordered_map<std::string, QueryHandler>   queries;

    struct WsSession;
    std::unordered_set<std::shared_ptr<WsSession>>  sessions;
    std::weak_ptr<WsSession>                        overlay_slot;
    std::uint64_t                                   next_id = 1;

    Impl(Settings s, Bus& b) : settings(std::move(s)), bus(b) {}

    // Defined out-of-line, after WsSession, since these call into it —
    // WsSession is only forward-declared at this point in the class body.
    void broadcast(const std::string& wire);
    void dispatch(const std::shared_ptr<WsSession>& from, const protocol::Message& msg);
    bool claim_overlay_slot(const std::shared_ptr<WsSession>& session);
    void release_overlay_slot(const std::shared_ptr<WsSession>& session);
};

// ── WsSession ──────────────────────────────────────────────────────────

struct WsHttpServer::Impl::WsSession : std::enable_shared_from_this<WsHttpServer::Impl::WsSession> {
    websocket::stream<beast::tcp_stream> ws;
    std::shared_ptr<Impl>                server;
    std::string                          role;
    std::uint64_t                        id;
    beast::flat_buffer                   buffer;
    std::deque<std::string>              write_queue;

    WsSession(beast::tcp_stream stream, std::shared_ptr<Impl> srv, std::string r, std::uint64_t sid)
        : ws(std::move(stream)), server(std::move(srv)), role(std::move(r)), id(sid) {}

    void run(const http::request<http::string_body>& req) {
        ws.set_option(websocket::stream_base::timeout::suggested(beast::role_type::server));
        ws.async_accept(req, [self = shared_from_this()](beast::error_code ec) { self->on_accept(ec); });
    }

    void on_accept(beast::error_code ec) {
        if (ec) {
            spdlog::warn("[ws] accept failed: {}", ec.message());
            return;
        }
        if (!server->claim_overlay_slot(shared_from_this())) {
            send(protocol::make_signal("sig:overlay.rejected", {{"reason", "overlay slot already taken"}}));
            do_close();
            return;
        }
        server->sessions.insert(shared_from_this());
        if (role == "overlay") {
            server->broadcast(protocol::make_signal("sig:overlay.owner", {{"connId", std::to_string(id)}}));
        }
        do_read();
    }

    void do_read() {
        ws.async_read(buffer, [self = shared_from_this()](beast::error_code ec, std::size_t n) {
            self->on_read(ec, n);
        });
    }

    void on_read(beast::error_code ec, std::size_t /*bytes*/) {
        if (ec) {
            if (ec != websocket::error::closed) spdlog::debug("[ws] read ended: {}", ec.message());
            server->sessions.erase(shared_from_this());
            server->release_overlay_slot(shared_from_this());
            return;
        }
        const std::string text = beast::buffers_to_string(buffer.data());
        buffer.consume(buffer.size());

        if (auto msg = protocol::parse(text)) {
            server->dispatch(shared_from_this(), *msg);
        } else {
            spdlog::warn("[ws] malformed frame dropped ({} bytes)", text.size());
        }
        do_read();
    }

    void send(const std::string& text) {
        const bool writing = !write_queue.empty();
        write_queue.push_back(text);
        if (!writing) do_write();
    }

    void do_write() {
        ws.text(true);
        ws.async_write(net::buffer(write_queue.front()),
                       [self = shared_from_this()](beast::error_code ec, std::size_t n) { self->on_write(ec, n); });
    }

    void on_write(beast::error_code ec, std::size_t /*bytes*/) {
        if (ec) {
            spdlog::debug("[ws] write failed: {}", ec.message());
            return;
        }
        write_queue.pop_front();
        if (!write_queue.empty()) do_write();
    }

    void do_close() {
        ws.async_close(websocket::close_code::policy_error, [self = shared_from_this()](beast::error_code) {});
    }
};

// ── Impl methods that call into WsSession (needs it complete) ───────────

void WsHttpServer::Impl::broadcast(const std::string& wire) {
    // Copy the set — a session's write may complete synchronously-ish and
    // mutate `sessions` via on_close during iteration otherwise.
    const auto snapshot = sessions;
    for (const auto& s : snapshot) s->send(wire);
}

void WsHttpServer::Impl::dispatch(const std::shared_ptr<WsSession>& from, const protocol::Message& msg) {
    if (msg.type.rfind("cmd:", 0) == 0) {
        if (auto it = commands.find(msg.type); it != commands.end()) {
            try {
                it->second(msg.data);
            } catch (const std::exception& e) {
                spdlog::warn("[ws] command '{}' failed: {}", msg.type, e.what());
            }
        } else {
            spdlog::warn("[ws] unknown command: {}", msg.type);
        }
        return;
    }
    if (msg.type.rfind("q:", 0) == 0) {
        if (!msg.id.has_value()) return;  // malformed query, nothing to correlate
        auto it = queries.find(msg.type);
        if (it == queries.end()) {
            from->send(protocol::make_err(msg.id, "unknown query: " + msg.type));
            return;
        }
        try {
            from->send(protocol::make_res(*msg.id, it->second(msg.data)));
        } catch (const std::exception& e) {
            from->send(protocol::make_err(msg.id, e.what()));
        }
        return;
    }
    spdlog::warn("[ws] unrecognised message type: {}", msg.type);
}

bool WsHttpServer::Impl::claim_overlay_slot(const std::shared_ptr<WsSession>& session) {
    if (session->role != "overlay") return true;
    if (auto current = overlay_slot.lock(); current && current != session) return false;
    overlay_slot = session;
    return true;
}

void WsHttpServer::Impl::release_overlay_slot(const std::shared_ptr<WsSession>& session) {
    if (overlay_slot.lock() == session) {
        overlay_slot.reset();
        broadcast(protocol::make_signal("sig:overlay.owner", {{"connId", nullptr}}));
    }
}

// ── HttpSession (plain HTTP, upgrades to WsSession for /ws) ─────────────

namespace {

class HttpSession : public std::enable_shared_from_this<HttpSession> {
  public:
    HttpSession(beast::tcp_stream stream, std::shared_ptr<WsHttpServer::Impl> server)
        : stream_(std::move(stream)), server_(std::move(server)) {}

    void run() { do_read(); }

  private:
    beast::tcp_stream                       stream_;
    std::shared_ptr<WsHttpServer::Impl>      server_;
    beast::flat_buffer                      buffer_;
    http::request<http::string_body>        req_;
    std::shared_ptr<http::response<http::string_body>> string_res_;
    std::shared_ptr<http::response<http::file_body>>   file_res_;

    void do_read() {
        req_ = {};
        stream_.expires_after(std::chrono::seconds(30));
        http::async_read(stream_, buffer_, req_,
                         [self = shared_from_this()](beast::error_code ec, std::size_t n) { self->on_read(ec, n); });
    }

    void on_read(beast::error_code ec, std::size_t /*bytes*/) {
        if (ec) return;  // client closed / timed out before sending a request; nothing to do

        if (websocket::is_upgrade(req_)) {
            handle_upgrade();
            return;
        }
        handle_http();
    }

    void handle_upgrade() {
        const auto target = parse_target(req_.target());
        if (target.path != "/ws") {
            write_string(http::status::not_found, "text/plain", "not found", /*close_after=*/true);
            return;
        }

        const auto roleIt = target.query.find("role");
        std::string role = roleIt != target.query.end() ? roleIt->second : "";
        if (role != "overlay" && role != "admin") role = "admin";

        if (!server_->settings.admin_token.empty()) {
            const auto tokIt = target.query.find("token");
            const std::string token = tokIt != target.query.end() ? tokIt->second : "";
            if (token != server_->settings.admin_token) {
                write_string(http::status::forbidden, "text/plain", "invalid token", /*close_after=*/true);
                return;
            }
        }

        const auto id = server_->next_id++;
        auto ws_session = std::make_shared<WsHttpServer::Impl::WsSession>(std::move(stream_), server_, role, id);
        ws_session->run(req_);
        // `this` (and req_) may now be destroyed; ws accept already extracted
        // what it needs from req_ synchronously before returning.
    }

    void handle_http() {
        const auto target = parse_target(req_.target());

        if (target.path == "/api/health") {
            write_string(http::status::ok, "application/json", R"({"ok":true})", /*close_after=*/true);
            return;
        }

        std::filesystem::path disk;
        if (target.path.rfind("/admin", 0) == 0) {
            std::string rest = target.path.substr(6);
            if (rest.empty() || rest == "/") rest = "/index.html";
            disk = safe_join(server_->settings.admin_dir, rest);
        } else if (target.path.rfind("/assets/", 0) == 0) {
            disk = safe_join(server_->settings.overlay_dir, target.path);
            if (disk.empty() || !std::filesystem::exists(disk)) {
                disk = safe_join(server_->settings.admin_dir, target.path);
            }
        } else if (target.path.rfind("/media/", 0) == 0) {
            disk = safe_join(server_->settings.assets_dir, target.path.substr(7));
        } else if (target.path == "/" || target.path.empty()) {
            disk = safe_join(server_->settings.overlay_dir, "/index.html");
        } else {
            // SPA fallback: unknown overlay routes serve the overlay shell.
            disk = safe_join(server_->settings.overlay_dir, "/index.html");
        }

        if (disk.empty()) {
            write_string(http::status::bad_request, "text/plain", "bad path", /*close_after=*/true);
            return;
        }
        serve_file(disk);
    }

    void serve_file(const std::filesystem::path& path) {
        beast::error_code ec;
        http::file_body::value_type body;
        body.open(path.string().c_str(), beast::file_mode::scan, ec);
        if (ec) {
            write_string(http::status::not_found, "text/plain", "not found", /*close_after=*/true);
            return;
        }

        file_res_ = std::make_shared<http::response<http::file_body>>(
            std::piecewise_construct, std::make_tuple(std::move(body)),
            std::make_tuple(http::status::ok, req_.version()));
        file_res_->set(http::field::content_type, mime_type(path));
        file_res_->set(http::field::access_control_allow_origin, "*");
        file_res_->prepare_payload();

        http::async_write(stream_, *file_res_,
                          [self = shared_from_this()](beast::error_code e, std::size_t n) { self->on_write(e, n); });
    }

    void write_string(http::status status, std::string_view content_type, std::string body, bool /*close_after*/) {
        string_res_ = std::make_shared<http::response<http::string_body>>(status, req_.version());
        string_res_->set(http::field::content_type, content_type);
        string_res_->set(http::field::access_control_allow_origin, "*");
        string_res_->body() = std::move(body);
        string_res_->prepare_payload();

        http::async_write(stream_, *string_res_,
                          [self = shared_from_this()](beast::error_code ec, std::size_t n) { self->on_write(ec, n); });
    }

    void on_write(beast::error_code /*ec*/, std::size_t /*bytes*/) {
        // Simplification: no HTTP keep-alive yet — every response closes the
        // connection. Fine for a handful of static assets per page load; the
        // persistent /ws connection carries all steady-state traffic.
        beast::error_code ec;
        stream_.socket().shutdown(tcp::socket::shutdown_send, ec);
    }
};

class Listener : public std::enable_shared_from_this<Listener> {
  public:
    Listener(std::shared_ptr<WsHttpServer::Impl> server, tcp::endpoint endpoint)
        : server_(std::move(server)), acceptor_(server_->ioc) {
        beast::error_code ec;
        acceptor_.open(endpoint.protocol(), ec);
        if (ec) throw std::runtime_error("[ws] acceptor open failed: " + ec.message());
        acceptor_.set_option(net::socket_base::reuse_address(true), ec);
        acceptor_.bind(endpoint, ec);
        if (ec) throw std::runtime_error("[ws] bind failed on port " + std::to_string(endpoint.port()) + ": " + ec.message());
        acceptor_.listen(net::socket_base::max_listen_connections, ec);
        if (ec) throw std::runtime_error("[ws] listen failed: " + ec.message());
    }

    void run() { do_accept(); }

  private:
    std::shared_ptr<WsHttpServer::Impl> server_;
    tcp::acceptor                        acceptor_;

    void do_accept() {
        acceptor_.async_accept(net::make_strand(server_->ioc),
                               [self = shared_from_this()](beast::error_code ec, tcp::socket socket) {
                                   self->on_accept(ec, std::move(socket));
                               });
    }

    void on_accept(beast::error_code ec, tcp::socket socket) {
        if (!ec) {
            std::make_shared<HttpSession>(beast::tcp_stream(std::move(socket)), server_)->run();
        }
        do_accept();
    }
};

}  // namespace

// ── WsHttpServer ─────────────────────────────────────────────────────────

WsHttpServer::WsHttpServer(Settings settings, Bus& bus)
    : impl_(std::make_shared<Impl>(std::move(settings), bus)) {}

WsHttpServer::~WsHttpServer() {
    if (impl_->bus_sub != 0) impl_->bus.off(impl_->bus_sub);
}

void WsHttpServer::on_command(std::string type, CommandHandler handler) {
    impl_->commands.emplace(std::move(type), std::move(handler));
}

void WsHttpServer::on_query(std::string type, QueryHandler handler) {
    impl_->queries.emplace(std::move(type), std::move(handler));
}

void WsHttpServer::send_signal(const std::string& type, nlohmann::json data) {
    impl_->broadcast(protocol::make_signal(type, std::move(data)));
}

void WsHttpServer::run() {
    // Capture impl_ (shared_ptr) by value so every async handler chain keeps
    // the Impl (io_context, acceptor, sessions) alive independent of this
    // call's stack frame.
    impl_->bus_sub = impl_->bus.on_any([impl = impl_](const BusFrame& frame) {
        if (protocol::is_public_signal(frame.event)) impl->broadcast(protocol::make_event(frame));
    });

    impl_->signals.async_wait([this](beast::error_code, int) { stop(); });

    const auto address = net::ip::make_address(impl_->settings.host == "0.0.0.0" ? "0.0.0.0" : impl_->settings.host);
    std::make_shared<Listener>(impl_, tcp::endpoint{address, impl_->settings.port})->run();

    spdlog::info("[ws] listening on {}:{}", impl_->settings.host, impl_->settings.port);
    impl_->ioc.run();
}

void WsHttpServer::stop() {
    impl_->ioc.stop();
}

}  // namespace ieom
