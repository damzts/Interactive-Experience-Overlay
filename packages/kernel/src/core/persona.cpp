#include "core/persona.h"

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
    const auto b = s.find_first_not_of(" \t\r\n");
    if (b == std::string::npos) return {};
    const auto e = s.find_last_not_of(" \t\r\n");
    return s.substr(b, e - b + 1);
}

// Stringify a JSON scalar the way JS String() would; object/array/null => "".
std::string scalar_to_string(const nlohmann::json& v) {
    if (v.is_null() || v.is_object() || v.is_array()) return {};
    if (v.is_string()) return v.get<std::string>();
    return v.dump();  // numbers / bools: 5, 5.5, true
}

}  // namespace

std::string render_event_template(const std::string& tmpl, const nlohmann::json& payload) {
    const nlohmann::json obj = payload.is_object() ? payload : nlohmann::json::object();

    static const std::regex field_re("\\{([a-zA-Z0-9_.:-]+)\\}");
    std::string out;
    auto begin = std::sregex_iterator(tmpl.begin(), tmpl.end(), field_re);
    auto end   = std::sregex_iterator();
    std::size_t last = 0;
    for (auto it = begin; it != end; ++it) {
        const auto& m = *it;
        out.append(tmpl, last, static_cast<std::size_t>(m.position()) - last);
        const std::string key = m[1].str();
        auto found = obj.find(key);
        if (found != obj.end()) out.append(scalar_to_string(*found));
        last = static_cast<std::size_t>(m.position() + m.length());
    }
    out.append(tmpl, last, tmpl.size() - last);

    // Collapse runs of 2+ whitespace to a single space, then trim.
    out = std::regex_replace(out, std::regex("\\s{2,}"), " ");
    return trim(out);
}

std::optional<std::string> select_chat_text(PersonaTriggerMode mode,
                                            const std::string& trigger_value,
                                            double chance,
                                            const std::string& text,
                                            double roll) {
    const std::string t = trim(text);
    switch (mode) {
        case PersonaTriggerMode::All:
            return t;
        case PersonaTriggerMode::Keyword:
            if (!trigger_value.empty() && to_lower(t).find(to_lower(trigger_value)) != std::string::npos) {
                return t;
            }
            return std::nullopt;
        case PersonaTriggerMode::Command: {
            if (trigger_value.empty()) return std::nullopt;
            const std::string prefix = "!" + to_lower(trigger_value);
            const std::string lower  = to_lower(t);
            if (lower == prefix) return std::string{};               // bare command, no body
            if (lower.rfind(prefix + " ", 0) == 0) return trim(t.substr(prefix.size()));
            return std::nullopt;
        }
        case PersonaTriggerMode::Chance:
            return roll < chance ? std::optional<std::string>(t) : std::nullopt;
    }
    return std::nullopt;
}

std::optional<PersonaEventSpeak> select_event_line(const std::vector<PersonaEventLine>& lines,
                                                   const std::string& event,
                                                   const nlohmann::json& payload,
                                                   double roll) {
    const PersonaEventLine* line = nullptr;
    for (const auto& l : lines) {
        if (l.enabled && l.event == event && !trim(l.tmpl).empty()) {
            line = &l;
            break;
        }
    }
    if (line == nullptr) return std::nullopt;
    if (line->chance.has_value() && roll >= *line->chance) return std::nullopt;

    const std::string text = render_event_template(line->tmpl, payload);
    if (text.empty()) return std::nullopt;

    std::string author = "persona";
    if (payload.is_object()) {
        if (auto u = payload.find("user"); u != payload.end() && u->is_string()) {
            author = u->get<std::string>();
        } else if (auto f = payload.find("from"); f != payload.end() && f->is_string()) {
            author = f->get<std::string>();
        }
    }
    return PersonaEventSpeak{author, text};
}

}  // namespace ieom
