#pragma once

#include <nlohmann/json.hpp>

#include <cstdint>
#include <functional>
#include <optional>
#include <string>
#include <unordered_map>
#include <vector>

namespace ieom {

using Rng = std::function<double()>;  // returns [0,1)

// Per-widget ambiance behaviour tuning (from config).
struct AmbianceWidgetBehavior {
    bool   enabled         = true;
    double open_chance     = 0.18;
    double close_chance    = 0.12;
    double interact_chance = 0.65;
};

// A candidate simulated action the ambiance tick may pick.
struct AmbianceCandidate {
    std::string                widget_id;
    std::string                action;       // "open" | "close" | "interact"
    std::optional<std::string> target_kind;
};

// Chance gate: <=0 never, >=1 always, else roll < chance. `roll` is a [0,1) draw.
bool should_trigger(double chance, double roll);

// Weighted pick biased toward widgets idle longest, away from the most recent
// one, with random jitter. Pure given an injected RNG + explicit `now`. Ported
// from the TS pickWeightedAction. Returns nullopt only for an empty list.
//
// RNG draw order: one jitter draw per candidate (in order), then one final
// draw to select along the cumulative weight — so tests can queue draws.
std::optional<AmbianceCandidate> pick_weighted_action(
    const std::vector<AmbianceCandidate>& candidates,
    std::int64_t min_action_gap_ms,
    const std::unordered_map<std::string, std::int64_t>& last_action_at_by_widget,
    const std::optional<std::string>& last_widget_id,
    std::int64_t now,
    const Rng& rng);

// Fixed-size ring of recent ambiance events, newest first (cap 10). Ported from
// the TS AmbianceHistoryBuffer.
class AmbianceHistoryBuffer {
  public:
    static constexpr std::size_t kLimit = 10;

    const std::vector<nlohmann::json>& get() const { return entries_; }

    bool clear();

    // Record an entry; `metadata` fields are merged into the stored object.
    nlohmann::json record(const std::string& type, const std::string& message,
                          nlohmann::json metadata, std::int64_t now);

  private:
    std::vector<nlohmann::json> entries_;
    std::uint64_t               sequence_ = 0;
};

}  // namespace ieom
