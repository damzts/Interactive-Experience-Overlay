#include "core/scheduler.h"

#include <algorithm>
#include <cmath>

namespace ieom {

namespace {
constexpr double kMsPerMinute = 60000.0;
const std::string kTransitioning = "TRANSITIONING";
}  // namespace

const ScheduledEvent* SchedulerPolicy::find(const std::string& id) const {
    for (const auto& e : events_) {
        if (e.id == id) return &e;
    }
    return nullptr;
}

// Mirrors the TS jitterMs: uniformly within [0.8, 1.2] of the base interval,
// inclusive endpoints (randBetween). rng_() provides the [0,1) draw.
std::int64_t SchedulerPolicy::jitter_delay(double interval_min) const {
    const double base = std::max(1.0, interval_min) * kMsPerMinute;
    const auto   lo   = static_cast<std::int64_t>(std::floor(base * 0.8));
    const auto   hi   = static_cast<std::int64_t>(std::ceil(base * 1.2));
    const std::int64_t span = hi - lo + 1;  // inclusive
    return lo + static_cast<std::int64_t>(std::floor(rng_() * static_cast<double>(span)));
}

bool SchedulerPolicy::in_cooldown(const ScheduledEvent& e, std::int64_t now) const {
    const auto cooldown_ms = static_cast<std::int64_t>(std::max(0.0, e.trig.cooldown_min) * kMsPerMinute);
    if (cooldown_ms == 0) return false;
    auto it = last_triggered_.find(e.id);
    return it != last_triggered_.end() && (now - it->second) < cooldown_ms;
}

bool SchedulerPolicy::allows_state(const ScheduledEvent& e, const std::string& state) const {
    const auto& allowed = e.trig.allowed_states;
    if (allowed.empty()) return true;
    return std::find(allowed.begin(), allowed.end(), state) != allowed.end();
}

void SchedulerPolicy::rebuild_queue(std::int64_t now) {
    queue_.clear();
    for (const auto& e : events_) {
        if (e.trig.enabled && e.trig.mode == TriggerMode::Interval && e.has_work) {
            queue_.push_back(QueueEntry{e.id, now + jitter_delay(e.trig.interval_min)});
        }
    }
    std::sort(queue_.begin(), queue_.end(),
              [](const QueueEntry& a, const QueueEntry& b) { return a.fire_at < b.fire_at; });
}

void SchedulerPolicy::reset(std::vector<ScheduledEvent> events, std::int64_t now) {
    events_ = std::move(events);
    idle_triggered_.clear();
    last_activity_ = now;
    rebuild_queue(now);
}

void SchedulerPolicy::note_activity(std::int64_t now) {
    last_activity_ = now;
    idle_triggered_.clear();
}

std::vector<ScheduledEvent> SchedulerPolicy::tick(std::int64_t now, const std::string& state) {
    std::vector<ScheduledEvent> fired;
    if (state == kTransitioning) return fired;  // suppressed mid-transition

    // ── Interval queue ───────────────────────────────────────────────
    std::sort(queue_.begin(), queue_.end(),
              [](const QueueEntry& a, const QueueEntry& b) { return a.fire_at < b.fire_at; });

    std::vector<QueueEntry> rescheduled;
    std::size_t i = 0;
    for (; i < queue_.size() && queue_[i].fire_at <= now; ++i) {
        const ScheduledEvent* e = find(queue_[i].event_id);
        if (e == nullptr || !e->trig.enabled || !e->has_work) continue;  // drops out until next reset

        if (!allows_state(*e, state) || in_cooldown(*e, now)) {
            rescheduled.push_back(QueueEntry{e->id, now + jitter_delay(e->trig.interval_min)});
            continue;
        }
        if (rng_() <= e->trig.chance) {
            last_triggered_[e->id] = now;
            fired.push_back(*e);
        }
        rescheduled.push_back(QueueEntry{e->id, now + jitter_delay(e->trig.interval_min)});
    }
    // Remove the processed prefix, keep the rest, add rescheduled entries.
    queue_.erase(queue_.begin(), queue_.begin() + static_cast<std::ptrdiff_t>(i));
    queue_.insert(queue_.end(), rescheduled.begin(), rescheduled.end());

    // ── Idle events ──────────────────────────────────────────────────
    // Each fires at most once per idle period; note_activity() re-arms them.
    for (const auto& e : events_) {
        if (!e.trig.enabled || e.trig.mode != TriggerMode::Idle || !e.has_work) continue;
        if (idle_triggered_.count(e.id) != 0) continue;
        const auto idle_ms = static_cast<std::int64_t>(std::max(1.0, e.trig.idle_min) * kMsPerMinute);
        if (now - last_activity_ < idle_ms) continue;

        idle_triggered_.insert(e.id);  // deadline reached: this idle period is spent
        if (!allows_state(e, state) || in_cooldown(e, now)) continue;
        if (rng_() <= e.trig.chance) {
            last_triggered_[e.id] = now;
            fired.push_back(e);
        }
    }

    std::sort(queue_.begin(), queue_.end(),
              [](const QueueEntry& a, const QueueEntry& b) { return a.fire_at < b.fire_at; });
    return fired;
}

std::optional<std::int64_t> SchedulerPolicy::next_wake_at() const {
    std::optional<std::int64_t> soonest;
    auto consider = [&](std::int64_t t) {
        if (!soonest.has_value() || t < *soonest) soonest = t;
    };

    if (!queue_.empty()) consider(queue_.front().fire_at);

    for (const auto& e : events_) {
        if (!e.trig.enabled || e.trig.mode != TriggerMode::Idle || !e.has_work) continue;
        if (idle_triggered_.count(e.id) != 0) continue;
        const auto idle_ms = static_cast<std::int64_t>(std::max(1.0, e.trig.idle_min) * kMsPerMinute);
        consider(last_activity_ + idle_ms);
    }
    return soonest;
}

}  // namespace ieom
