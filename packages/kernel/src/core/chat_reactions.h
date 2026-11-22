#pragma once

#include <nlohmann/json.hpp>

#include <cstdint>
#include <string>
#include <unordered_map>
#include <vector>

namespace ieom {

// A chat message delivered on the `chat:message` bus event (from Twitch or a
// simulation path).
struct ChatMessage {
    std::string              user;
    std::string              text;
    std::string              color;
    std::vector<std::string> badges;
    std::string              channel;
    std::string              source;  // "twitch" | "simulation"
};

enum class ChatMatchType { Keyword, Command, Regex };

struct ChatReactionMatch {
    ChatMatchType type = ChatMatchType::Keyword;
    std::string   value;  // keyword substring / command name (no '!') / regex string
};

struct ChatReactionRule {
    std::string       id;
    std::string       label;
    bool              enabled = true;
    ChatReactionMatch match;
    nlohmann::json    actions = nlohmann::json::array();  // opaque EventAction[]
    nlohmann::json    effects = nlohmann::json::array();  // opaque EffectConfig[]
    std::int64_t      cooldown_ms = 0;
};

// A rule that fired, with the synthetic EventConfig JSON (effects/actions
// interpolated) the adapter dispatches via `scheduler:fired`.
struct ChatReactionFire {
    std::string    rule_id;
    nlohmann::json event;
};

// Pure matcher. Ported from the TS ChatReactionManager: keyword (case-insensitive
// substring), command (`!name` exact or `!name ` prefix), or regex matching;
// per-rule cooldown; and {{user}}/{{text}}/{{channel}} interpolation (single or
// double braces) into the fired effects/actions. For command rules, {{text}} is
// the message body with the `!name` prefix stripped.
class ChatReactionMatcher {
  public:
    void set_rules(std::vector<ChatReactionRule> rules) { rules_ = std::move(rules); }

    std::vector<ChatReactionFire> evaluate(const ChatMessage& msg, std::int64_t now);

  private:
    bool matches_text(const ChatReactionMatch& match, const std::string& text) const;
    bool on_cooldown(const ChatReactionRule& rule, std::int64_t now) const;

    std::vector<ChatReactionRule>                 rules_;
    std::unordered_map<std::string, std::int64_t> cooldowns_;  // rule id -> last fired ms
};

}  // namespace ieom
