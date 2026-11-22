#include "core/chat_reactions.h"

#include <catch2/catch_test_macros.hpp>

#include <string>
#include <vector>

using ieom::ChatMatchType;
using ieom::ChatMessage;
using ieom::ChatReactionMatcher;
using ieom::ChatReactionRule;

namespace {

ChatReactionRule rule(std::string id, ChatMatchType type, std::string value) {
    ChatReactionRule r;
    r.id = std::move(id);
    r.label = r.id;
    r.enabled = true;
    r.match = {type, std::move(value)};
    return r;
}

ChatMessage msg(std::string user, std::string text, std::string channel = "chan") {
    ChatMessage m;
    m.user = std::move(user);
    m.text = std::move(text);
    m.channel = std::move(channel);
    m.source = "twitch";
    return m;
}

std::vector<std::string> fired_ids(const std::vector<ieom::ChatReactionFire>& v) {
    std::vector<std::string> out;
    for (const auto& f : v) out.push_back(f.rule_id);
    return out;
}

}  // namespace

TEST_CASE("keyword matches case-insensitive substring", "[chat]") {
    ChatReactionMatcher m;
    m.set_rules({rule("r1", ChatMatchType::Keyword, "hype")});

    REQUIRE(fired_ids(m.evaluate(msg("bob", "so much HYPE today"), 0)) == std::vector<std::string>{"r1"});
    REQUIRE(m.evaluate(msg("bob", "nothing here"), 0).empty());
}

TEST_CASE("command matches exact and prefix, not a longer word", "[chat]") {
    ChatReactionMatcher m;
    m.set_rules({rule("r1", ChatMatchType::Command, "hype")});

    REQUIRE_FALSE(m.evaluate(msg("bob", "!hype"), 0).empty());          // exact
    REQUIRE_FALSE(m.evaluate(msg("bob", "!hype the crowd"), 0).empty()); // prefix + space
    REQUIRE(m.evaluate(msg("bob", "!hyped"), 0).empty());               // longer word, no match
}

TEST_CASE("regex matches, invalid regex never throws", "[chat]") {
    ChatReactionMatcher m;
    m.set_rules({rule("r1", ChatMatchType::Regex, "^gg\\b")});
    REQUIRE_FALSE(m.evaluate(msg("bob", "gg well played"), 0).empty());
    REQUIRE(m.evaluate(msg("bob", "ggez"), 0).empty());

    ChatReactionMatcher bad;
    bad.set_rules({rule("r2", ChatMatchType::Regex, "([unclosed")});
    REQUIRE(bad.evaluate(msg("bob", "anything"), 0).empty());  // no throw, no match
}

TEST_CASE("disabled rule never fires", "[chat]") {
    ChatReactionMatcher m;
    auto r = rule("r1", ChatMatchType::Keyword, "hi");
    r.enabled = false;
    m.set_rules({r});
    REQUIRE(m.evaluate(msg("bob", "hi there"), 0).empty());
}

TEST_CASE("cooldown blocks refire until it elapses", "[chat]") {
    ChatReactionMatcher m;
    auto r = rule("r1", ChatMatchType::Keyword, "hi");
    r.cooldown_ms = 1000;
    m.set_rules({r});

    REQUIRE_FALSE(m.evaluate(msg("bob", "hi"), 0).empty());
    REQUIRE(m.evaluate(msg("bob", "hi"), 500).empty());    // within cooldown
    REQUIRE_FALSE(m.evaluate(msg("bob", "hi"), 1000).empty());
}

TEST_CASE("interpolates {{user}}/{{text}}/{{channel}} into the fired event", "[chat]") {
    ChatReactionMatcher m;
    auto r = rule("r1", ChatMatchType::Keyword, "wave");
    r.effects = nlohmann::json::array({{{"caption", "{{user}} says {{text}} in {{channel}}"}}});
    m.set_rules({r});

    const auto fired = m.evaluate(msg("bob", "wave hello", "mychan"), 0);
    REQUIRE(fired.size() == 1);
    REQUIRE(fired[0].event.at("effects").at(0).at("caption") == "bob says wave hello in mychan");
}

TEST_CASE("command rule strips the !name prefix from {{text}}", "[chat]") {
    ChatReactionMatcher m;
    auto r = rule("r1", ChatMatchType::Command, "say");
    r.actions = nlohmann::json::array({{{"kind", "speak"}, {"line", "{{text}}"}}});
    m.set_rules({r});

    const auto fired = m.evaluate(msg("bob", "!say hello world"), 0);
    REQUIRE(fired.size() == 1);
    REQUIRE(fired[0].event.at("actions").at(0).at("line") == "hello world");
}
