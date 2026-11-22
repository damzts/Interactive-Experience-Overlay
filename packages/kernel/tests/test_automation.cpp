#include "core/automation.h"

#include <catch2/catch_test_macros.hpp>

#include <string>
#include <vector>

using ieom::AutomationEngine;
using ieom::AutomationRule;
using ieom::TriggerSource;

namespace {

AutomationRule kernel_rule(std::string id, std::string event,
                           std::string action_kind = "noop") {
    AutomationRule r;
    r.id = std::move(id);
    r.enabled = true;
    r.trigger.source = TriggerSource::Kernel;
    r.trigger.event = std::move(event);
    r.action = {{"kind", std::move(action_kind)}};
    return r;
}

std::vector<std::string> fired_ids(const std::vector<AutomationRule>& v) {
    std::vector<std::string> out;
    for (const auto& r : v) out.push_back(r.id);
    return out;
}

const nlohmann::json kEmpty = nlohmann::json::object();

}  // namespace

TEST_CASE("kernel rule fires on its event only", "[automation]") {
    AutomationEngine eng;
    eng.set_rules({kernel_rule("r1", "scene:changed")});

    REQUIRE(fired_ids(eng.evaluate("scene:changed", kEmpty, "DESKTOP", 0)) ==
            std::vector<std::string>{"r1"});
    REQUIRE(eng.evaluate("chat:message", kEmpty, "DESKTOP", 0).empty());
}

TEST_CASE("field-match filter restricts firing", "[automation]") {
    AutomationEngine eng;
    auto r = kernel_rule("r1", "chat:message");
    r.trigger.match = {{"command", "!hype"}};
    eng.set_rules({r});

    REQUIRE(eng.evaluate("chat:message", {{"command", "!lurk"}}, "DESKTOP", 0).empty());
    REQUIRE(fired_ids(eng.evaluate("chat:message", {{"command", "!hype"}}, "DESKTOP", 0)) ==
            std::vector<std::string>{"r1"});
}

TEST_CASE("sceneIs gates firing by current scene", "[automation]") {
    AutomationEngine eng;
    auto r = kernel_rule("r1", "tick");
    r.trigger.scene_is = {"LOBBY"};
    eng.set_rules({r});

    REQUIRE(eng.evaluate("tick", kEmpty, "DESKTOP", 0).empty());
    REQUIRE(fired_ids(eng.evaluate("tick", kEmpty, "LOBBY", 0)) == std::vector<std::string>{"r1"});
}

TEST_CASE("disabled rule never fires", "[automation]") {
    AutomationEngine eng;
    auto r = kernel_rule("r1", "tick");
    r.enabled = false;
    eng.set_rules({r});
    REQUIRE(eng.evaluate("tick", kEmpty, "DESKTOP", 0).empty());
}

TEST_CASE("widget rule matches the inner signal of a widget:signal frame", "[automation]") {
    AutomationEngine eng;
    AutomationRule r;
    r.id = "w1";
    r.trigger.source = TriggerSource::Widget;
    r.trigger.event = "quest:complete";
    r.trigger.widget_id = "quest-42";
    r.action = {{"kind", "overlay-trigger"}};
    eng.set_rules({r});

    // wrong widget source -> no fire
    REQUIRE(eng.evaluate("widget:signal",
                         {{"source", "quest-99"}, {"event", "quest:complete"}, {"payload", {}}},
                         "DESKTOP", 0)
                .empty());
    // right source + event -> fire
    REQUIRE(fired_ids(eng.evaluate("widget:signal",
                                   {{"source", "quest-42"}, {"event", "quest:complete"}, {"payload", {}}},
                                   "DESKTOP", 0)) == std::vector<std::string>{"w1"});
}

TEST_CASE("cooldown blocks refire until it elapses", "[automation]") {
    AutomationEngine eng;
    auto r = kernel_rule("r1", "tick");
    r.trigger.cooldown_ms = 1000;
    eng.set_rules({r});

    REQUIRE(fired_ids(eng.evaluate("tick", kEmpty, "DESKTOP", 0)) == std::vector<std::string>{"r1"});
    REQUIRE(eng.evaluate("tick", kEmpty, "DESKTOP", 500).empty());    // within cooldown
    REQUIRE(fired_ids(eng.evaluate("tick", kEmpty, "DESKTOP", 1000)) == std::vector<std::string>{"r1"});
}

TEST_CASE("everyN fires on every Nth match", "[automation]") {
    AutomationEngine eng;
    auto r = kernel_rule("r1", "tick");
    r.trigger.every_n = 2;
    eng.set_rules({r});

    REQUIRE(eng.evaluate("tick", kEmpty, "DESKTOP", 0).empty());        // 1st
    REQUIRE_FALSE(eng.evaluate("tick", kEmpty, "DESKTOP", 0).empty());  // 2nd fires
    REQUIRE(eng.evaluate("tick", kEmpty, "DESKTOP", 0).empty());        // 3rd
    REQUIRE_FALSE(eng.evaluate("tick", kEmpty, "DESKTOP", 0).empty());  // 4th fires
}

TEST_CASE("windowCount fires once enough matches land within the window", "[automation]") {
    AutomationEngine eng;
    auto r = kernel_rule("r1", "tick");
    r.trigger.window_count = 3;
    r.trigger.window_ms = 1000;
    eng.set_rules({r});

    REQUIRE(eng.evaluate("tick", kEmpty, "DESKTOP", 0).empty());         // 1 in window
    REQUIRE(eng.evaluate("tick", kEmpty, "DESKTOP", 100).empty());       // 2 in window
    REQUIRE_FALSE(eng.evaluate("tick", kEmpty, "DESKTOP", 200).empty()); // 3 in window -> fire
}

TEST_CASE("signal-emit rule does not fire off a synthetic signal (single-hop)", "[automation]") {
    AutomationEngine eng;
    AutomationRule r;
    r.id = "s1";
    r.trigger.source = TriggerSource::Widget;
    r.trigger.event = "echo";
    r.action = {{"kind", "signal-emit"}};
    eng.set_rules({r});

    // non-synthetic payload -> fires
    REQUIRE_FALSE(eng.evaluate("widget:signal",
                               {{"source", "w"}, {"event", "echo"}, {"payload", {{"x", 1}}}},
                               "DESKTOP", 0)
                      .empty());
    // synthetic payload -> suppressed
    REQUIRE(eng.evaluate("widget:signal",
                         {{"source", "w"}, {"event", "echo"}, {"payload", {{"__synthetic", true}}}},
                         "DESKTOP", 0)
                .empty());
}
