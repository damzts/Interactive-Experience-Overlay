#include "core/config.h"

namespace ieom {

namespace {

// Array section accessor: returns the array or an empty one.
nlohmann::json array_section(const Config& cfg, const std::string& key) {
    nlohmann::json s = cfg.section(key);
    return s.is_array() ? s : nlohmann::json::array();
}

std::vector<std::string> string_array(const nlohmann::json& j, const std::string& key) {
    std::vector<std::string> out;
    if (auto it = j.find(key); it != j.end() && it->is_array()) {
        for (const auto& v : *it) {
            if (v.is_string()) out.push_back(v.get<std::string>());
        }
    }
    return out;
}

bool nonempty_array(const nlohmann::json& j, const std::string& key) {
    auto it = j.find(key);
    return it != j.end() && it->is_array() && !it->empty();
}

}  // namespace

nlohmann::json Config::section(const std::string& key) const {
    auto it = root_.find(key);
    return it == root_.end() ? nlohmann::json(nullptr) : *it;
}

void Config::apply_patch(const nlohmann::json& patch) {
    if (!patch.is_object()) return;
    for (auto it = patch.begin(); it != patch.end(); ++it) root_[it.key()] = it.value();
}

std::vector<ScheduledEvent> parse_scheduled_events(const Config& cfg) {
    std::vector<ScheduledEvent> out;
    for (const auto& e : array_section(cfg, "sourceEvents")) {
        if (!e.is_object()) continue;
        ScheduledEvent se;
        se.id = e.value("id", std::string{});
        se.has_work = nonempty_array(e, "effects") || nonempty_array(e, "actions");

        const nlohmann::json a = e.value("auto", nlohmann::json::object());
        se.trig.enabled      = a.value("enabled", false);
        se.trig.mode         = a.value("mode", std::string{"interval"}) == "idle"
                                   ? TriggerMode::Idle : TriggerMode::Interval;
        se.trig.interval_min = a.value("intervalMin", 5.0);
        se.trig.idle_min     = a.value("idleMin", 5.0);
        se.trig.chance       = a.value("chance", 1.0);
        se.trig.cooldown_min = a.value("cooldownMin", 0.0);
        se.trig.allowed_states = string_array(a, "allowedStates");

        se.definition = e;
        out.push_back(std::move(se));
    }
    return out;
}

std::vector<AutomationRule> parse_automation_rules(const Config& cfg) {
    std::vector<AutomationRule> out;
    for (const auto& r : array_section(cfg, "automationRules")) {
        if (!r.is_object()) continue;
        AutomationRule ar;
        ar.id = r.value("id", std::string{});
        ar.enabled = r.value("enabled", true);

        const nlohmann::json t = r.value("trigger", nlohmann::json::object());
        ar.trigger.source = t.value("source", std::string{"kernel"}) == "widget"
                                ? TriggerSource::Widget : TriggerSource::Kernel;
        ar.trigger.event = t.value("event", std::string{});
        if (auto w = t.find("widgetId"); w != t.end() && w->is_string() && !w->get<std::string>().empty()) {
            ar.trigger.widget_id = w->get<std::string>();
        }
        ar.trigger.match        = t.value("match", nlohmann::json::object());
        ar.trigger.scene_is     = string_array(t, "sceneIs");
        ar.trigger.cooldown_ms  = t.value("cooldownMs", static_cast<std::int64_t>(0));
        ar.trigger.every_n      = t.value("everyN", 0);
        ar.trigger.window_count = t.value("windowCount", 0);
        ar.trigger.window_ms    = t.value("windowMs", static_cast<std::int64_t>(60000));

        ar.action = r.value("action", nlohmann::json::object());
        out.push_back(std::move(ar));
    }
    return out;
}

std::vector<ChatReactionRule> parse_chat_reaction_rules(const Config& cfg) {
    std::vector<ChatReactionRule> out;
    for (const auto& r : array_section(cfg, "chatReactions")) {
        if (!r.is_object()) continue;
        ChatReactionRule cr;
        cr.id = r.value("id", std::string{});
        cr.label = r.value("label", std::string{});
        cr.enabled = r.value("enabled", true);

        const nlohmann::json m = r.value("match", nlohmann::json::object());
        const std::string type = m.value("type", std::string{"keyword"});
        cr.match.type = type == "command" ? ChatMatchType::Command
                        : type == "regex" ? ChatMatchType::Regex
                                          : ChatMatchType::Keyword;
        cr.match.value = m.value("value", std::string{});

        cr.actions = r.value("actions", nlohmann::json::array());
        cr.effects = r.value("effects", nlohmann::json::array());
        cr.cooldown_ms = r.value("cooldownMs", static_cast<std::int64_t>(0));
        out.push_back(std::move(cr));
    }
    return out;
}

PersonaConfig parse_persona_config(const Config& cfg) {
    PersonaConfig pc;
    const nlohmann::json p = cfg.section("persona");
    if (!p.is_object()) return pc;

    pc.enabled     = p.value("enabled", false);
    pc.cooldown_ms = p.value("cooldownMs", static_cast<std::int64_t>(0));
    const std::string mode = p.value("triggerMode", std::string{"command"});
    pc.trigger_mode = mode == "all"     ? PersonaTriggerMode::All
                      : mode == "keyword" ? PersonaTriggerMode::Keyword
                      : mode == "chance"  ? PersonaTriggerMode::Chance
                                          : PersonaTriggerMode::Command;
    pc.trigger_value = p.value("triggerValue", std::string{});
    pc.chance        = p.value("chance", 0.0);
    pc.max_chars     = p.value("maxChars", 200);

    if (auto it = p.find("eventLines"); it != p.end() && it->is_array()) {
        for (const auto& l : *it) {
            if (!l.is_object()) continue;
            PersonaEventLine line;
            line.enabled = l.value("enabled", true);
            line.event   = l.value("event", std::string{});
            line.tmpl    = l.value("template", std::string{});
            if (auto c = l.find("chance"); c != l.end() && c->is_number()) line.chance = c->get<double>();
            pc.event_lines.push_back(std::move(line));
        }
    }
    return pc;
}

}  // namespace ieom
