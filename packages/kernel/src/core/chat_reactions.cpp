#include "core/chat_reactions.h"

#include <algorithm>
#include <cctype>
#include <regex>

namespace ieom {

namespace {

std::string to_lower(std::string s) {
    std::transform(s.begin(), s.end(), s.begin(),
                   [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
    return s;
}

std::string trim(const std::string& s) {
    const auto begin = s.find_first_not_of(" \t\r\n");
    if (begin == std::string::npos) return {};
    const auto end = s.find_last_not_of(" \t\r\n");
    return s.substr(begin, end - begin + 1);
}

// Replace {{token}} / {token} (optional braces, case-insensitive) with value.
std::string replace_token(const std::string& in, const std::string& token, const std::string& value) {
    const std::regex re("\\{\\{?" + token + "\\}?\\}", std::regex::icase);
    return std::regex_replace(in, re, value);
}

std::string interpolate_string(const std::string& in, const ChatMessage& msg, const std::string& body) {
    std::string out = replace_token(in, "user", msg.user);
    out = replace_token(out, "text", body);
    out = replace_token(out, "channel", msg.channel);
    return out;
}

// Deep-walk JSON, interpolating every string leaf.
nlohmann::json interpolate(const nlohmann::json& value, const ChatMessage& msg, const std::string& body) {
    if (value.is_string()) {
        return interpolate_string(value.get<std::string>(), msg, body);
    }
    if (value.is_array()) {
        nlohmann::json out = nlohmann::json::array();
        for (const auto& v : value) out.push_back(interpolate(v, msg, body));
        return out;
    }
    if (value.is_object()) {
        nlohmann::json out = nlohmann::json::object();
        for (auto it = value.begin(); it != value.end(); ++it) out[it.key()] = interpolate(it.value(), msg, body);
        return out;
    }
    return value;
}

}  // namespace

bool ChatReactionMatcher::matches_text(const ChatReactionMatch& match, const std::string& text) const {
    const std::string t = trim(text);
    switch (match.type) {
        case ChatMatchType::Keyword:
            return to_lower(t).find(to_lower(match.value)) != std::string::npos;
        case ChatMatchType::Command: {
            const std::string lt  = to_lower(t);
            const std::string cmd = "!" + to_lower(match.value);
            return lt == cmd || lt.rfind(cmd + " ", 0) == 0;  // exact or `!cmd ` prefix
        }
        case ChatMatchType::Regex:
            try {
                return std::regex_search(t, std::regex(match.value, std::regex::icase));
            } catch (const std::regex_error&) {
                return false;
            }
    }
    return false;
}

bool ChatReactionMatcher::on_cooldown(const ChatReactionRule& rule, std::int64_t now) const {
    if (rule.cooldown_ms <= 0) return false;
    auto it = cooldowns_.find(rule.id);
    return it != cooldowns_.end() && (now - it->second) < rule.cooldown_ms;
}

std::vector<ChatReactionFire> ChatReactionMatcher::evaluate(const ChatMessage& msg, std::int64_t now) {
    std::vector<ChatReactionFire> fired;
    for (const auto& rule : rules_) {
        if (!rule.enabled) continue;
        if (!matches_text(rule.match, msg.text)) continue;
        if (on_cooldown(rule, now)) continue;

        cooldowns_[rule.id] = now;

        // For command rules, {{text}} is the body with the `!name` prefix removed.
        std::string body = msg.text;
        if (rule.match.type == ChatMatchType::Command) {
            const std::size_t strip = rule.match.value.size() + 1;  // '!' + name
            body = trim(strip <= msg.text.size() ? msg.text.substr(strip) : std::string{});
        }

        nlohmann::json event = {
            {"id", rule.id},
            {"label", rule.label},
            {"icon", ""},
            {"color", ""},
            {"desc", ""},
            {"effects", interpolate(rule.effects, msg, body)},
            {"actions", interpolate(rule.actions, msg, body)},
            {"auto", {{"enabled", false}, {"mode", "interval"}, {"intervalMin", 0},
                      {"idleMin", 0}, {"chance", 1}, {"cooldownMin", 0}}},
        };
        fired.push_back(ChatReactionFire{rule.id, std::move(event)});
    }
    return fired;
}

}  // namespace ieom
