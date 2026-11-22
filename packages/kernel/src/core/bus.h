#pragma once

#include <nlohmann/json.hpp>

#include <cstdint>
#include <functional>
#include <optional>
#include <string>
#include <unordered_map>
#include <vector>

namespace ieom {

// Metadata envelope stamped on every emitted event. Mirrors the TS BusFrame so
// the transport adapter can forward public frames to clients verbatim as
// `ev:<event>` wire messages.
struct BusFrame {
    std::string               event;
    nlohmann::json            payload;
    std::optional<std::string> source;  // set when emitted via a BoundBus
    std::int64_t              ts = 0;    // ms since epoch at emit time
    std::uint64_t             seq = 0;   // monotonically increasing
};

// In-process, in-order event bus. Integrations publish here instead of calling
// each other directly — the only coupling between them is event names + payload
// shapes. Payloads are JSON for flexibility and zero-cost forwarding to the wire.
//
// Not thread-safe by itself; the composition root drives emits from a single
// loop (adapters marshal external callbacks onto it). This mirrors the TS
// single-threaded EventEmitter model.
class Bus {
  public:
    using Handler       = std::function<void(const nlohmann::json&)>;
    using AnyHandler    = std::function<void(const BusFrame&)>;
    using Subscription  = std::uint64_t;

    // Subscribe to one event by name. Returns a token for off().
    Subscription on(const std::string& event, Handler handler);

    // Observe every frame (used by the transport forwarder, automation, trace).
    Subscription on_any(AnyHandler handler);

    // Cancel a subscription obtained from on()/on_any(). Safe to call once.
    void off(Subscription token);

    // Publish an event. Delivers to named subscribers, then to on_any observers.
    void emit(const std::string& event, nlohmann::json payload,
              std::optional<std::string> source = std::nullopt);

    // Last assigned sequence number (0 before the first emit).
    std::uint64_t seq() const { return seq_; }

    // Remove all subscriptions (called on kernel shutdown).
    void clear();

  private:
    struct NamedSub { Subscription token; Handler handler; };

    std::unordered_map<std::string, std::vector<NamedSub>> named_;
    std::vector<std::pair<Subscription, AnyHandler>>       any_;
    Subscription next_token_ = 1;
    std::uint64_t seq_ = 0;
};

// Thin wrapper that stamps a fixed source on every emitted frame, so a given
// integration's events are attributable. Analogue of TS BoundBus / bus.for().
class BoundBus {
  public:
    BoundBus(Bus& bus, std::string source) : bus_(bus), source_(std::move(source)) {}

    void emit(const std::string& event, nlohmann::json payload) {
        bus_.emit(event, std::move(payload), source_);
    }
    Bus::Subscription on(const std::string& event, Bus::Handler handler) {
        return bus_.on(event, std::move(handler));
    }
    Bus::Subscription on_any(Bus::AnyHandler handler) {
        return bus_.on_any(std::move(handler));
    }
    Bus& raw() { return bus_; }

  private:
    Bus&        bus_;
    std::string source_;
};

}  // namespace ieom
