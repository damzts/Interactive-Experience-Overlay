#include "core/config.h"

#include <catch2/catch_test_macros.hpp>

using ieom::Config;
using ieom::PersonaTriggerMode;
using ieom::TriggerMode;
using ieom::TriggerSource;

TEST_CASE("section access and patch are top-level", "[config]") {
    Config cfg(nlohmann::json{{"a", 1}, {"b", {{"x", 1}}}});
    REQUIRE(cfg.has_section("a"));
    REQUIRE(cfg.section("a") == 1);
    REQUIRE(cfg.section("missing").is_null());

    cfg.apply_patch({{"b", {{"y", 2}}}, {"c", 3}});
    REQUIRE(cfg.section("b") == nlohmann::json{{"y", 2}});  // section replaced wholesale
    REQUIRE(cfg.section("c") == 3);
    REQUIRE(cfg.section("a") == 1);                          // untouched
}

TEST_CASE("parse_scheduled_events maps auto-trigger and has_work", "[config]") {
    Config cfg(nlohmann::json{{"sourceEvents", {
        {{"id", "e1"}, {"effects", {{{"kind", "glitch"}}}},
         {"auto", {{"enabled", true}, {"mode", "idle"}, {"idleMin", 3},
                   {"chance", 0.5}, {"allowedStates", {"LOBBY"}}}}},
        {{"id", "e2"}, {"effects", nlohmann::json::array()}, {"actions", nlohmann::json::array()},
         {"auto", {{"enabled", false}}}},
    }}});

    const auto events = parse_scheduled_events(cfg);
    REQUIRE(events.size() == 2);
    REQUIRE(events[0].id == "e1");
    REQUIRE(events[0].has_work);
    REQUIRE(events[0].trig.enabled);
    REQUIRE(events[0].trig.mode == TriggerMode::Idle);
    REQUIRE(events[0].trig.idle_min == 3.0);
    REQUIRE(events[0].trig.chance == 0.5);
    REQUIRE(events[0].trig.allowed_states == std::vector<std::string>{"LOBBY"});
    REQUIRE(events[0].definition.at("id") == "e1");  // full def forwarded
    REQUIRE_FALSE(events[1].has_work);               // no effects/actions
}

TEST_CASE("parse_automation_rules maps trigger + stateful conditions", "[config]") {
    Config cfg(nlohmann::json{{"automationRules", {
        {{"id", "r1"}, {"enabled", true},
         {"trigger", {{"source", "widget"}, {"event", "quest:done"}, {"widgetId", "q1"},
                      {"match", {{"tier", "gold"}}}, {"sceneIs", {"DESKTOP"}},
                      {"cooldownMs", 1000}, {"everyN", 3}}},
         {"action", {{"kind", "overlay-trigger"}}}},
    }}});

    const auto rules = parse_automation_rules(cfg);
    REQUIRE(rules.size() == 1);
    const auto& r = rules[0];
    REQUIRE(r.id == "r1");
    REQUIRE(r.trigger.source == TriggerSource::Widget);
    REQUIRE(r.trigger.event == "quest:done");
    REQUIRE(r.trigger.widget_id.value() == "q1");
    REQUIRE(r.trigger.match.at("tier") == "gold");
    REQUIRE(r.trigger.scene_is == std::vector<std::string>{"DESKTOP"});
    REQUIRE(r.trigger.cooldown_ms == 1000);
    REQUIRE(r.trigger.every_n == 3);
    REQUIRE(r.trigger.window_ms == 60000);  // default
    REQUIRE(r.action.at("kind") == "overlay-trigger");
}

TEST_CASE("parse_chat_reaction_rules maps match type", "[config]") {
    Config cfg(nlohmann::json{{"chatReactions", {
        {{"id", "c1"}, {"label", "hype"}, {"enabled", true},
         {"match", {{"type", "command"}, {"value", "hype"}}}, {"cooldownMs", 5000}},
    }}});
    const auto rules = parse_chat_reaction_rules(cfg);
    REQUIRE(rules.size() == 1);
    REQUIRE(rules[0].match.type == ieom::ChatMatchType::Command);
    REQUIRE(rules[0].match.value == "hype");
    REQUIRE(rules[0].cooldown_ms == 5000);
}

TEST_CASE("parse_persona_config maps mode and event lines", "[config]") {
    Config cfg(nlohmann::json{{"persona", {
        {"enabled", true}, {"cooldownMs", 3000}, {"triggerMode", "keyword"},
        {"triggerValue", "ene"}, {"maxChars", 150},
        {"eventLines", {{{"event", "twitch:raid"}, {"template", "hi {from}"}, {"chance", 0.5}}}},
    }}});
    const auto p = parse_persona_config(cfg);
    REQUIRE(p.enabled);
    REQUIRE(p.cooldown_ms == 3000);
    REQUIRE(p.trigger_mode == PersonaTriggerMode::Keyword);
    REQUIRE(p.trigger_value == "ene");
    REQUIRE(p.max_chars == 150);
    REQUIRE(p.event_lines.size() == 1);
    REQUIRE(p.event_lines[0].event == "twitch:raid");
    REQUIRE(p.event_lines[0].chance.value() == 0.5);
}

TEST_CASE("parsers tolerate missing sections", "[config]") {
    Config empty;
    REQUIRE(parse_scheduled_events(empty).empty());
    REQUIRE(parse_automation_rules(empty).empty());
    REQUIRE(parse_chat_reaction_rules(empty).empty());
    REQUIRE_FALSE(parse_persona_config(empty).enabled);
}
