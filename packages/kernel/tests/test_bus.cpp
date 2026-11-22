#include "core/bus.h"

#include <catch2/catch_test_macros.hpp>

#include <string>
#include <vector>

using ieom::Bus;
using ieom::BusFrame;

TEST_CASE("named subscribers receive matching payloads only", "[bus]") {
    Bus bus;
    std::vector<int> chat_hits;
    std::vector<int> scene_hits;

    bus.on("chat:message", [&](const nlohmann::json& p) { chat_hits.push_back(p.at("n").get<int>()); });
    bus.on("scene:changed", [&](const nlohmann::json& p) { scene_hits.push_back(p.at("n").get<int>()); });

    bus.emit("chat:message", {{"n", 1}});
    bus.emit("scene:changed", {{"n", 2}});
    bus.emit("chat:message", {{"n", 3}});

    REQUIRE(chat_hits == std::vector<int>{1, 3});
    REQUIRE(scene_hits == std::vector<int>{2});
}

TEST_CASE("on_any observes every frame with increasing seq", "[bus]") {
    Bus bus;
    std::vector<BusFrame> frames;
    bus.on_any([&](const BusFrame& f) { frames.push_back(f); });

    bus.emit("a", {{"k", "v"}});
    bus.emit("b", nlohmann::json::object(), std::string{"twitch"});

    REQUIRE(frames.size() == 2);
    REQUIRE(frames[0].event == "a");
    REQUIRE(frames[0].seq == 1);
    REQUIRE_FALSE(frames[0].source.has_value());
    REQUIRE(frames[1].event == "b");
    REQUIRE(frames[1].seq == 2);
    REQUIRE(frames[1].source.has_value());
    REQUIRE(frames[1].source.value() == "twitch");
    REQUIRE(bus.seq() == 2);
}

TEST_CASE("off cancels a subscription", "[bus]") {
    Bus bus;
    int count = 0;
    const auto token = bus.on("tick", [&](const nlohmann::json&) { ++count; });

    bus.emit("tick", nlohmann::json::object());
    bus.off(token);
    bus.emit("tick", nlohmann::json::object());

    REQUIRE(count == 1);
}

TEST_CASE("a handler subscribing during dispatch does not fire in the same emit", "[bus]") {
    Bus bus;
    int inner = 0;
    bus.on("go", [&](const nlohmann::json&) {
        bus.on("go", [&](const nlohmann::json&) { ++inner; });
    });

    bus.emit("go", nlohmann::json::object());  // registers inner, must not call it
    REQUIRE(inner == 0);
    bus.emit("go", nlohmann::json::object());  // now inner fires once
    REQUIRE(inner == 1);
}

TEST_CASE("BoundBus stamps a fixed source", "[bus]") {
    Bus bus;
    ieom::BoundBus bound(bus, "ambiance");
    std::vector<BusFrame> frames;
    bus.on_any([&](const BusFrame& f) { frames.push_back(f); });

    bound.emit("ambiance:tick", {{"phase", 1}});

    REQUIRE(frames.size() == 1);
    REQUIRE(frames[0].source.has_value());
    REQUIRE(frames[0].source.value() == "ambiance");
}
