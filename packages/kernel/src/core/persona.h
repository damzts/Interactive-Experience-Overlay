#pragma once

#include <nlohmann/json.hpp>

#include <cstdint>
#include <optional>
#include <string>
#include <vector>

namespace ieom {

enum class PersonaTriggerMode { All, Keyword, Command, Chance };

// A templated reaction to a bus event (e.g. raid, scene change, silence).
struct PersonaEventLine {
    bool                  enabled = true;
    std::string           event;       // bus event name to react to
    std::string           tmpl;        // template with {field} placeholders
    std::optional<double> chance;      // nullopt = always
};

// The slice of PersonaConfig the pure selection logic needs (the LLM "brain"
// and voice/TTS settings are the Phase-5 adapter's concern).
struct PersonaConfig {
    bool                         enabled      = false;
    std::int64_t                 cooldown_ms  = 0;
    PersonaTriggerMode           trigger_mode = PersonaTriggerMode::Command;
    std::string                  trigger_value;
    double                       chance       = 0.0;
    int                          max_chars    = 200;
    std::vector<PersonaEventLine> event_lines;
};

// Resolve {field} placeholders from a (flat) payload object; unknown/object/null
// fields become empty, then runs of whitespace collapse and the result is
// trimmed. Ported from the TS renderEventTemplate.
std::string render_event_template(const std::string& tmpl, const nlohmann::json& payload);

// Decide whether a chat message qualifies to be spoken, per trigger mode:
//   All     -> the message text
//   Keyword -> text iff it contains trigger_value (case-insensitive)
//   Command -> "" for a bare "!value", or the body after "!value ", else no match
//   Chance  -> text iff roll < chance
// Returns nullopt when the message does not qualify. An empty string means
// "qualified but nothing to say" (the caller skips speaking). `roll` is a [0,1)
// draw used only by Chance mode.
std::optional<std::string> select_chat_text(PersonaTriggerMode mode,
                                            const std::string& trigger_value,
                                            double chance,
                                            const std::string& text,
                                            double roll);

// The first event line matching `event` (enabled, non-empty template), with its
// chance roll passed and `author` resolved from payload.user / payload.from /
// "persona". Returns nullopt if no line matches, the chance roll fails, or the
// rendered text is empty.
struct PersonaEventSpeak {
    std::string author;
    std::string text;
};
std::optional<PersonaEventSpeak> select_event_line(const std::vector<PersonaEventLine>& lines,
                                                   const std::string& event,
                                                   const nlohmann::json& payload,
                                                   double roll);

}  // namespace ieom
