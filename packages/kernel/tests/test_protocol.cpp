#include "protocol/envelope.h"
#include "protocol/public_signals.h"

#include <catch2/catch_test_macros.hpp>

using ieom::BusFrame;
using ieom::protocol::is_public_signal;
using ieom::protocol::make_err;
using ieom::protocol::make_event;
using ieom::protocol::make_res;
using ieom::protocol::make_signal;
using ieom::protocol::parse;

TEST_CASE("parse accepts a well-formed message with id and data", "[protocol]") {
    const auto m = parse(R"({"t":"q:sync","id":7,"d":{"x":1}})");
    REQUIRE(m.has_value());
    REQUIRE(m->type == "q:sync");
    REQUIRE(m->id.value() == 7);
    REQUIRE(m->data.at("x") == 1);
}

TEST_CASE("parse defaults data to an empty object when omitted", "[protocol]") {
    const auto m = parse(R"({"t":"cmd:panic"})");
    REQUIRE(m.has_value());
    REQUIRE_FALSE(m->id.has_value());
    REQUIRE(m->data.is_object());
    REQUIRE(m->data.empty());
}

TEST_CASE("parse rejects malformed input", "[protocol]") {
    REQUIRE_FALSE(parse("not json").has_value());
    REQUIRE_FALSE(parse("[1,2,3]").has_value());        // not an object
    REQUIRE_FALSE(parse(R"({"d":{}})").has_value());     // missing t
    REQUIRE_FALSE(parse(R"({"t":123})").has_value());    // t not a string
}

TEST_CASE("make_res carries the correlation id and data", "[protocol]") {
    const auto wire = make_res(42, {{"ok", true}});
    const auto m = parse(wire);
    REQUIRE(m.has_value());
    REQUIRE(m->type == "res");
    REQUIRE(m->id.value() == 42);
    REQUIRE(m->data.at("ok") == true);
}

TEST_CASE("make_err carries an optional id and a message", "[protocol]") {
    const auto with_id = parse(make_err(5, "boom"));
    REQUIRE(with_id->type == "err");
    REQUIRE(with_id->id.value() == 5);
    REQUIRE(with_id->data.at("message") == "boom");

    const auto without_id = parse(make_err(std::nullopt, "boom2"));
    REQUIRE_FALSE(without_id->id.has_value());
}

TEST_CASE("make_signal carries no id", "[protocol]") {
    const auto m = parse(make_signal("sig:state", {{"state", "LOBBY"}}));
    REQUIRE(m->type == "sig:state");
    REQUIRE_FALSE(m->id.has_value());
    REQUIRE(m->data.at("state") == "LOBBY");
}

TEST_CASE("make_event prefixes ev: and carries the BusFrame fields", "[protocol]") {
    BusFrame frame{"chat:message", {{"user", "bob"}}, std::string{"twitch"}, 1234, 9};
    const auto m = parse(make_event(frame));
    REQUIRE(m->type == "ev:chat:message");
    REQUIRE(m->data.at("event") == "chat:message");
    REQUIRE(m->data.at("payload").at("user") == "bob");
    REQUIRE(m->data.at("seq") == 9);
    REQUIRE(m->data.at("ts") == 1234);
    REQUIRE(m->data.at("source") == "twitch");
}

TEST_CASE("public signal allowlist", "[protocol]") {
    REQUIRE(is_public_signal("chat:message"));
    REQUIRE(is_public_signal("persona:speak"));
    REQUIRE(is_public_signal("twitch:follow"));
    REQUIRE(is_public_signal("audio:beat"));
    REQUIRE_FALSE(is_public_signal("scene:changed"));    // internal lifecycle event
    REQUIRE_FALSE(is_public_signal("config:changed"));
    REQUIRE_FALSE(is_public_signal("automation:rules:changed"));
}
