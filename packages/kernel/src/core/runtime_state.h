#pragma once

#include "core/scene.h"
#include "ports/integration.h"

#include <nlohmann/json.hpp>

#include <optional>
#include <string>
#include <unordered_map>
#include <unordered_set>
#include <vector>

namespace ieom {

// Session-only runtime state (RAM, lost on restart). Zero I/O on the hot path —
// runtime decisions read from here, never from SQLite. Ported from the TS
// RuntimeStateStore; the ambiance-leader field is dropped because the single
// overlay slot makes leader election moot.
class RuntimeStateStore : public Integration {
  public:
    std::string   name() const override { return "RuntimeStateStore"; }
    void          init() override { status_ = ManagerStatus::Idle; }
    void          start() override { status_ = ManagerStatus::Running; }
    void          stop() override { status_ = ManagerStatus::Stopped; }
    void          dispose() override { status_ = ManagerStatus::Stopped; }
    ManagerStatus status() const override { return status_; }

    // ── Scene ────────────────────────────────────────────────────
    const std::string& current_scene() const { return current_scene_; }
    void set_current_scene(std::string s) { current_scene_ = std::move(s); }

    bool transition_in_progress() const { return transition_in_progress_; }
    void set_transition_in_progress(bool v) { transition_in_progress_ = v; }

    // ── Overlay connection ───────────────────────────────────────
    bool overlay_connected() const { return overlay_connected_; }
    void set_overlay_connected(bool v) { overlay_connected_ = v; }

    const std::optional<std::string>& overlay_conn_id() const { return overlay_conn_id_; }
    void set_overlay_conn_id(std::optional<std::string> id) { overlay_conn_id_ = std::move(id); }

    // ── Widget state ─────────────────────────────────────────────
    const std::unordered_set<std::string>& open_widget_ids() const { return open_widget_ids_; }
    bool is_widget_open(const std::string& id) const { return open_widget_ids_.count(id) != 0; }
    void open_widget(const std::string& id) { open_widget_ids_.insert(id); }
    void close_widget(const std::string& id) { open_widget_ids_.erase(id); }
    void toggle_widget(const std::string& id);
    void sync_open_widgets(const std::vector<std::string>& ids);

    // Latest client-reported presentation facts (opaque to the kernel).
    void set_presentation_state(const std::string& key, nlohmann::json value) {
        presentation_[key] = std::move(value);
    }

    // ── Simulation metrics ───────────────────────────────────────
    int  accepted_simulated_toggles() const { return accepted_; }
    int  rejected_simulated_toggles() const { return rejected_; }
    void increment_accepted() { ++accepted_; }
    void increment_rejected() { ++rejected_; }
    void reset_simulation_metrics() { accepted_ = 0; rejected_ = 0; }

    // Snapshot for q:sync hydration / diagnostics.
    nlohmann::json snapshot() const;

  private:
    ManagerStatus                   status_ = ManagerStatus::Idle;
    std::string                     current_scene_ = state::Desktop;
    bool                            transition_in_progress_ = false;
    bool                            overlay_connected_ = false;
    std::optional<std::string>      overlay_conn_id_;
    std::unordered_set<std::string> open_widget_ids_;
    std::unordered_map<std::string, nlohmann::json> presentation_;
    int                             accepted_ = 0;
    int                             rejected_ = 0;
};

}  // namespace ieom
