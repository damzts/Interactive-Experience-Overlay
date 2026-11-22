#include "core/bus.h"
#include "core/scene.h"

#include <catch2/catch_test_macros.hpp>

#include <string>
#include <vector>

using ieom::BusFrame;
using ieom::SceneManager;

namespace {
// Collect every frame emitted during a test for assertions.
struct Recorder {
    std::vector<BusFrame> frames;
    explicit Recorder(ieom::Bus& bus) { bus.on_any([this](const BusFrame& f) { frames.push_back(f); }); }
    const BusFrame* find(const std::string& event) const {
        for (const auto& f : frames) if (f.event == event) return &f;
        return nullptr;
    }
};
}  // namespace

TEST_CASE("scene starts on DESKTOP", "[scene]") {
    ieom::Bus bus;
    SceneManager scene(bus);
    REQUIRE(scene.current() == "DESKTOP");
    REQUIRE(scene.previous() == "DESKTOP");
}

TEST_CASE("transition updates state and emits scene:changed + transition:start", "[scene]") {
    ieom::Bus bus;
    Recorder rec(bus);
    SceneManager scene(bus);

    const auto result = scene.transition("LOBBY", nlohmann::json::array({"fade"}),
                                         nlohmann::json::array({"zoom"}));

    REQUIRE(result.ok);
    REQUIRE(scene.current() == "LOBBY");
    REQUIRE(scene.previous() == "DESKTOP");

    const auto* changed = rec.find("scene:changed");
    REQUIRE(changed != nullptr);
    REQUIRE(changed->payload.at("from") == "DESKTOP");
    REQUIRE(changed->payload.at("to") == "LOBBY");

    const auto* ts = rec.find("transition:start");
    REQUIRE(ts != nullptr);
    REQUIRE(ts->payload.at("from") == "DESKTOP");
    REQUIRE(ts->payload.at("to") == "LOBBY");
    REQUIRE(ts->payload.at("exit") == nlohmann::json::array({"fade"}));
    REQUIRE(ts->payload.at("intro") == nlohmann::json::array({"zoom"}));
}

TEST_CASE("transition to the current scene is rejected", "[scene]") {
    ieom::Bus bus;
    Recorder rec(bus);
    SceneManager scene(bus);

    const auto result = scene.transition("DESKTOP");
    REQUIRE_FALSE(result.ok);
    REQUIRE(result.error == "Already in DESKTOP");
    REQUIRE(rec.find("scene:changed") == nullptr);  // nothing emitted
}

TEST_CASE("transition to the reserved TRANSITIONING state is rejected", "[scene]") {
    ieom::Bus bus;
    SceneManager scene(bus);
    const auto result = scene.transition("TRANSITIONING");
    REQUIRE_FALSE(result.ok);
    REQUIRE(scene.current() == "DESKTOP");
}

TEST_CASE("force_state snaps without a transition pipeline", "[scene]") {
    ieom::Bus bus;
    Recorder rec(bus);
    SceneManager scene(bus);

    scene.force_state("LOBBY");

    REQUIRE(scene.current() == "LOBBY");
    REQUIRE(rec.find("scene:changed") != nullptr);
    REQUIRE(rec.find("transition:start") == nullptr);  // no pipeline on a force
}

TEST_CASE("trigger_overlay emits overlay:trigger with its payload", "[scene]") {
    ieom::Bus bus;
    Recorder rec(bus);
    SceneManager scene(bus);

    scene.trigger_overlay(nlohmann::json{{"effect", "death"}, {"sfx", "boom.wav"}});

    const auto* t = rec.find("overlay:trigger");
    REQUIRE(t != nullptr);
    REQUIRE(t->payload.at("effect") == "death");
    REQUIRE(t->payload.at("sfx") == "boom.wav");
}
