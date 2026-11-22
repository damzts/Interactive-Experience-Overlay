#pragma once

#include <nlohmann/json.hpp>

#include <cstdint>
#include <optional>
#include <string>
#include <unordered_map>
#include <vector>

namespace ieom {

enum class TriggerSource { Kernel, Widget };

// One automation rule: "when <trigger> → do <action>". Field-match conditions
// only, no scripting. `action` is opaque EventAction JSON forwarded on fire.
struct AutomationTrigger {
    TriggerSource              source = TriggerSource::Kernel;
    std::string                event;                 // kernel event name OR widget signal event
    std::optional<std::string> widget_id;             // widget source only; empty = any source
    nlohmann::json             match = nlohmann::json::object();  // field-match; empty = any
    std::vector<std::string>   scene_is;              // empty = any scene

    // Stateful conditions (evaluated by AutomationGate):
    std::int64_t cooldown_ms  = 0;      // min gap between firings; 0 = none
    int          every_n      = 0;      // fire every Nth match; 0/1 = every
    int          window_count = 0;      // fire when N matches land within window; 0/1 = off
    std::int64_t window_ms    = 60000;  // window size for window_count
};

struct AutomationRule {
    std::string        id;
    bool               enabled = true;
    AutomationTrigger  trigger;
    nlohmann::json     action = nlohmann::json::object();  // opaque EventAction
};

// Stateful per-rule firing gate (cooldown / everyN / window). RAM-only, keyed
// by rule id. Ported from the TS createAutomationGate: everyN and windowCount
// observe every match (counters advance even while another condition blocks);
// cooldown is checked last and does not consume counts. On fire, lastFiredAt
// updates and the window clears.
class AutomationGate {
  public:
    bool allow(const AutomationRule& rule, std::int64_t now);
    void clear() { state_.clear(); }

  private:
    struct RuleState {
        std::int64_t              last_fired_at = 0;
        std::int64_t              match_count   = 0;
        std::vector<std::int64_t> window_times;
    };
    std::unordered_map<std::string, RuleState> state_;
};

// Evaluates rules against every bus frame. Kernel-trigger rules match bus
// events directly; widget-trigger rules match the inner signal of a
// `widget:signal` frame. Returns the rules that fire, in order — the adapter
// dispatches each action via the shared scheduler:fired pipeline.
class AutomationEngine {
  public:
    void set_rules(std::vector<AutomationRule> rules) { rules_ = std::move(rules); }
    const std::vector<AutomationRule>& rules() const { return rules_; }

    std::vector<AutomationRule> evaluate(const std::string& event,
                                         const nlohmann::json& payload,
                                         const std::string& current_state,
                                         std::int64_t now);

  private:
    std::vector<AutomationRule> rules_;
    AutomationGate              gate_;
};

// Payloads produced by signal-emit actions carry this marker (single-hop guard).
inline constexpr const char* kSyntheticSignalKey = "__synthetic";
bool is_synthetic_signal_payload(const nlohmann::json& payload);

}  // namespace ieom
