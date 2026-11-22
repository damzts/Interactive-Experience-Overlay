#pragma once

#include "core/automation.h"
#include "core/chat_reactions.h"
#include "core/persona.h"
#include "core/scheduler.h"

#include <nlohmann/json.hpp>

#include <string>
#include <vector>

namespace ieom {

// In-memory AppConfig. Held as JSON (the whole config blob) so the persistence
// and transport layers move it around with zero marshalling, and the
// per-section write model from the TS kernel is preserved. Typed domain structs
// are produced on demand by the parse_* functions below.
class Config {
  public:
    Config() : root_(nlohmann::json::object()) {}
    explicit Config(nlohmann::json root)
        : root_(root.is_object() ? std::move(root) : nlohmann::json::object()) {}

    const nlohmann::json& root() const { return root_; }

    // A top-level section, or null JSON when absent.
    nlohmann::json section(const std::string& key) const;
    bool           has_section(const std::string& key) const { return root_.contains(key); }

    // Replace one whole top-level section.
    void set_section(const std::string& key, nlohmann::json value) { root_[key] = std::move(value); }

    // Shallow top-level merge (config:patch semantics): each key in `patch`
    // replaces that section wholesale.
    void apply_patch(const nlohmann::json& patch);

  private:
    nlohmann::json root_;
};

// ── Section parsers (config JSON -> typed domain structs) ─────────────
// Missing/partial fields fall back to defaults. These are the single place that
// knows the AppConfig JSON shape.

std::vector<ScheduledEvent>   parse_scheduled_events(const Config& cfg);     // from "sourceEvents"
std::vector<AutomationRule>   parse_automation_rules(const Config& cfg);     // from "automationRules"
std::vector<ChatReactionRule> parse_chat_reaction_rules(const Config& cfg);  // from "chatReactions"
PersonaConfig                 parse_persona_config(const Config& cfg);        // from "persona"

}  // namespace ieom
