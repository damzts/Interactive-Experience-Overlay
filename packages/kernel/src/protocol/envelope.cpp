#include "protocol/envelope.h"

namespace ieom::protocol {

namespace {

nlohmann::json build(const std::string& type, std::optional<std::int64_t> id, nlohmann::json data) {
    nlohmann::json j = {{"t", type}};
    if (id.has_value()) j["id"] = *id;
    if (!data.is_null()) j["d"] = std::move(data);
    return j;
}

}  // namespace

std::optional<Message> parse(const std::string& text) {
    nlohmann::json j = nlohmann::json::parse(text, nullptr, /*allow_exceptions=*/false);
    if (j.is_discarded() || !j.is_object()) return std::nullopt;

    auto t = j.find("t");
    if (t == j.end() || !t->is_string()) return std::nullopt;

    Message m;
    m.type = t->get<std::string>();
    if (auto idIt = j.find("id"); idIt != j.end() && idIt->is_number_integer()) {
        m.id = idIt->get<std::int64_t>();
    }
    if (auto dIt = j.find("d"); dIt != j.end()) m.data = *dIt;
    return m;
}

std::string make_res(std::int64_t id, nlohmann::json data) {
    return build("res", id, std::move(data)).dump();
}

std::string make_err(std::optional<std::int64_t> id, const std::string& message) {
    return build("err", id, {{"message", message}}).dump();
}

std::string make_signal(const std::string& type, nlohmann::json data) {
    return build(type, std::nullopt, std::move(data)).dump();
}

std::string make_event(const BusFrame& frame) {
    nlohmann::json d = {{"event", frame.event}, {"payload", frame.payload}, {"seq", frame.seq}, {"ts", frame.ts}};
    if (frame.source.has_value()) d["source"] = *frame.source;
    return build("ev:" + frame.event, std::nullopt, std::move(d)).dump();
}

}  // namespace ieom::protocol
