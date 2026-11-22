#pragma once

#include "core/bus.h"

#include <nlohmann/json.hpp>

#include <cstdint>
#include <optional>
#include <string>

namespace ieom::protocol {

// One parsed inbound wire message: `{"t": "<type>", "id"?: <n>, "d"?: <payload>}`.
// See packages/kernel/docs/protocol.md for the full catalog.
struct Message {
    std::string                 type;
    std::optional<std::int64_t> id;
    nlohmann::json               data = nlohmann::json::object();
};

// Parse one text frame. Returns nullopt on malformed JSON, a non-object, or a
// missing/non-string "t" field.
std::optional<Message> parse(const std::string& text);

// `res` — successful reply to a `q:*` query, correlated by id.
std::string make_res(std::int64_t id, nlohmann::json data);

// `err` — failed query/command. `id` is present for queries, absent for a
// command-side failure.
std::string make_err(std::optional<std::int64_t> id, const std::string& message);

// A `sig:*` (or any other bare) message with no correlation id. `type` must
// already carry its prefix, e.g. "sig:state".
std::string make_signal(const std::string& type, nlohmann::json data = nlohmann::json::object());

// `ev:<event>` — a domain bus event forwarded verbatim as a BusFrame.
std::string make_event(const BusFrame& frame);

}  // namespace ieom::protocol
