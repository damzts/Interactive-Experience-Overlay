#include "core/automation.h"

#include <algorithm>
#include <limits>

namespace ieom {

bool is_synthetic_signal_payload(const nlohmann::json& payload) {
    return payload.is_object() && payload.value(kSyntheticSignalKey, false);
}

namespace {

// True when every key in `match` equals the corresponding field in `payload`.
// Empty/absent match matches everything; a non-object payload matches nothing
// (unless match is empty).
bool matches(const nlohmann::json& match, const nlohmann::json& payload) {
    if (!match.is_object() || match.empty()) return true;
    if (!payload.is_object()) return false;
    for (auto it = match.begin(); it != match.end(); ++it) {
        auto found = payload.find(it.key());
        if (found == payload.end() || *found != it.value()) return false;
    }
    return true;
}

}  // namespace

bool AutomationGate::allow(const AutomationRule& rule, std::int64_t now) {
    const auto& t = rule.trigger;
    const std::int64_t cooldown     = t.cooldown_ms > 0 ? t.cooldown_ms : 0;
    const int          every_n      = t.every_n >= 2 ? t.every_n : 0;
    const int          window_count = t.window_count >= 2 ? t.window_count : 0;
    if (cooldown == 0 && every_n == 0 && window_count == 0) return true;

    auto it = state_.find(rule.id);
    if (it == state_.end()) {
        RuleState fresh;
        fresh.last_fired_at = std::numeric_limits<std::int64_t>::min();
        it = state_.emplace(rule.id, std::move(fresh)).first;
    }
    RuleState& s = it->second;

    bool pass = true;

    if (every_n != 0) {
        s.match_count += 1;
        if (s.match_count % every_n != 0) pass = false;
    }

    if (window_count != 0) {
        const std::int64_t window_ms = t.window_ms > 0 ? t.window_ms : 60000;
        s.window_times.push_back(now);
        const std::int64_t cutoff = now - window_ms;
        auto first_keep = std::find_if(s.window_times.begin(), s.window_times.end(),
                                       [cutoff](std::int64_t ts) { return ts >= cutoff; });
        s.window_times.erase(s.window_times.begin(), first_keep);
        if (static_cast<int>(s.window_times.size()) < window_count) pass = false;
    }

    // Skip the cooldown test before the first fire (last_fired_at is the "never"
    // sentinel), which also avoids signed overflow on now - INT64_MIN.
    if (pass && cooldown != 0 && s.last_fired_at != std::numeric_limits<std::int64_t>::min() &&
        (now - s.last_fired_at) < cooldown) {
        pass = false;
    }

    if (pass) {
        s.last_fired_at = now;
        if (window_count != 0) s.window_times.clear();
    }
    return pass;
}

std::vector<AutomationRule> AutomationEngine::evaluate(const std::string& event,
                                                       const nlohmann::json& payload,
                                                       const std::string& current_state,
                                                       std::int64_t now) {
    std::vector<AutomationRule> fired;

    const bool is_widget_signal = (event == "widget:signal");
    // widget:signal payload shape: { source, event, payload }
    const bool sig_ok = is_widget_signal && payload.is_object();
    const std::string sig_source = sig_ok ? payload.value("source", std::string{}) : std::string{};
    const std::string sig_event  = sig_ok ? payload.value("event", std::string{}) : std::string{};
    const nlohmann::json sig_payload =
        sig_ok && payload.contains("payload") ? payload.at("payload") : nlohmann::json::object();

    for (const auto& rule : rules_) {
        if (!rule.enabled) continue;
        const auto& t = rule.trigger;

        if (t.source == TriggerSource::Widget) {
            if (!sig_ok) continue;
            if (t.event != sig_event) continue;
            if (t.widget_id.has_value() && *t.widget_id != sig_source) continue;
            if (!matches(t.match, sig_payload)) continue;
        } else {
            if (t.event != event) continue;
            if (!matches(t.match, payload)) continue;
        }

        if (!t.scene_is.empty() &&
            std::find(t.scene_is.begin(), t.scene_is.end(), current_state) == t.scene_is.end()) {
            continue;
        }

        if (!gate_.allow(rule, now)) continue;

        // Single-hop guard: a signal-emit rule must not fire off an already
        // synthetic (signal-emit-produced) widget signal.
        if (rule.action.value("kind", std::string{}) == "signal-emit" && sig_ok &&
            is_synthetic_signal_payload(sig_payload)) {
            continue;
        }

        fired.push_back(rule);
    }
    return fired;
}

}  // namespace ieom
