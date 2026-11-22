#pragma once

#include "core/bus.h"
#include "ports/integration.h"

#include <nlohmann/json.hpp>

#include <string>

namespace ieom {

// Scene identity is a string id (a row in the scenes table). Only two ids are
// reserved by the engine; every other id is a user scene and an equal citizen.
namespace state {
inline constexpr const char* Desktop       = "DESKTOP";        // built-in boot scene
inline constexpr const char* Transitioning = "TRANSITIONING";  // machine phase, not navigable
}  // namespace state

struct TransitionResult {
    bool        ok = false;
    std::string error;
};

// The scene state machine — the backbone of the engine. Owns the current scene
// and validates transitions. Nothing outside this decides the visual state.
//
// Emits (to the bus; the transport adapter translates these to wire signals):
//   scene:changed    { from, to }                 — canonical state change
//   transition:start { from, to, exit, intro }    — play a transition pipeline
//   overlay:trigger  { ...payload }               — fire a one-shot effect bundle
//
// Unlike the TS SceneManager (which split a private EventEmitter from the bus),
// everything here flows through the one bus — a single observable seam.
class SceneManager : public Integration {
  public:
    explicit SceneManager(Bus& bus) : bus_(bus) {}

    std::string   name() const override { return "SceneManager"; }
    void          init() override { status_ = ManagerStatus::Idle; }
    void          start() override { status_ = ManagerStatus::Running; }
    void          stop() override { status_ = ManagerStatus::Stopped; }
    void          dispose() override { status_ = ManagerStatus::Stopped; }
    ManagerStatus status() const override { return status_; }

    const std::string& current() const { return current_; }
    const std::string& previous() const { return previous_; }

    // Request a transition. Rejects the reserved TRANSITIONING target and a
    // no-op (already in `target`). On success, state updates immediately
    // (overlay is eventually consistent) and the two events above are emitted.
    TransitionResult transition(const std::string& target,
                                nlohmann::json exit  = nlohmann::json::array(),
                                nlohmann::json intro = nlohmann::json::array());

    // Snap to a state with no transition pipeline (the panic path). Emits
    // scene:changed only.
    void force_state(const std::string& target);

    // Fire a one-shot overlay effect bundle. Emits overlay:trigger.
    void trigger_overlay(nlohmann::json payload);

  private:
    Bus&          bus_;
    std::string   current_  = state::Desktop;
    std::string   previous_ = state::Desktop;
    ManagerStatus status_   = ManagerStatus::Idle;
};

}  // namespace ieom
