#include "core/ambiance.h"

#include <algorithm>

namespace ieom {

bool should_trigger(double chance, double roll) {
    if (chance <= 0.0) return false;
    if (chance >= 1.0) return true;
    return roll < chance;
}

std::optional<AmbianceCandidate> pick_weighted_action(
    const std::vector<AmbianceCandidate>& candidates,
    std::int64_t min_action_gap_ms,
    const std::unordered_map<std::string, std::int64_t>& last_action_at_by_widget,
    const std::optional<std::string>& last_widget_id,
    std::int64_t now,
    const Rng& rng) {
    if (candidates.empty()) return std::nullopt;
    if (candidates.size() == 1) return candidates.front();

    const bool has_other_than_last =
        last_widget_id.has_value() &&
        std::any_of(candidates.begin(), candidates.end(),
                    [&](const AmbianceCandidate& c) { return c.widget_id != *last_widget_id; });

    const double gap = static_cast<double>(std::max<std::int64_t>(1, min_action_gap_ms));

    std::vector<double> weights;
    weights.reserve(candidates.size());
    double total = 0.0;
    for (const auto& c : candidates) {
        std::int64_t last = 0;
        if (auto it = last_action_at_by_widget.find(c.widget_id); it != last_action_at_by_widget.end()) {
            last = it->second;
        }
        const double age = static_cast<double>(now - last);
        double weight = std::max(0.1, age / gap);
        if (last_widget_id.has_value() && c.widget_id == *last_widget_id && has_other_than_last) {
            weight *= 0.2;
        }
        weight += rng() * 0.75;
        weights.push_back(weight);
        total += weight;
    }

    double target = rng() * total;
    AmbianceCandidate picked = candidates.back();
    for (std::size_t i = 0; i < candidates.size(); ++i) {
        target -= weights[i];
        if (target <= 0.0) {
            picked = candidates[i];
            break;
        }
    }
    return picked;
}

bool AmbianceHistoryBuffer::clear() {
    if (entries_.empty()) return false;
    entries_.clear();
    return true;
}

nlohmann::json AmbianceHistoryBuffer::record(const std::string& type, const std::string& message,
                                             nlohmann::json metadata, std::int64_t now) {
    nlohmann::json entry = metadata.is_object() ? std::move(metadata) : nlohmann::json::object();
    entry["id"] = "ambiance-history-" + std::to_string(now) + "-" + std::to_string(++sequence_);
    entry["timestamp"] = now;
    entry["type"] = type;
    entry["message"] = message;

    entries_.insert(entries_.begin(), std::move(entry));
    if (entries_.size() > kLimit) entries_.resize(kLimit);
    return entries_.front();
}

}  // namespace ieom
