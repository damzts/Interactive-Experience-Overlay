#pragma once

#include <nlohmann/json.hpp>

#include <cstdint>
#include <functional>
#include <optional>
#include <string>
#include <unordered_map>
#include <unordered_set>
#include <vector>

namespace ieom {

enum class TriggerMode { Interval, Idle };

// The auto-trigger slice of an EventConfig the scheduler cares about.
struct AutoTrigger {
    bool                     enabled      = false;
    TriggerMode              mode         = TriggerMode::Interval;
    double                   interval_min = 5.0;   // fire ~every N minutes (interval)
    double                   idle_min     = 5.0;   // fire after N idle minutes (idle)
    double                   chance       = 1.0;   // 0..1 roll when eligible
    double                   cooldown_min = 0.0;   // min gap between fires of this event
    std::vector<std::string> allowed_states;        // empty = any scene
};

// A schedulable event. `definition` is the opaque full EventConfig JSON that the
// adapter forwards on `scheduler:fired`; the policy only inspects id/has_work/trig.
struct ScheduledEvent {
    std::string    id;
    bool           has_work = false;  // effects[] or actions[] non-empty
    AutoTrigger    trig;
    nlohmann::json definition;        // forwarded verbatim when it fires
};

// Pure scheduling policy. Deterministic given an injected RNG and explicit
// timestamps — no timers, no clock, no bus. A Phase-3 adapter owns the real
// timer: it arms on next_wake_at(), calls tick() on expiry, and emits
// `scheduler:fired` for each returned event.
//
// Ported from the TS EventScheduler: interval events on a jittered priority
// queue, idle events gated on inactivity, both honouring chance, cooldown, and
// an optional scene whitelist, and fully suppressed while TRANSITIONING.
class SchedulerPolicy {
  public:
    using Rng = std::function<double()>;  // returns [0,1)

    explicit SchedulerPolicy(Rng rng) : rng_(std::move(rng)) {}

    // Replace the event set and (re)build the interval queue relative to `now`.
    // Clears the idle-triggered set (fresh start / config change).
    void reset(std::vector<ScheduledEvent> events, std::int64_t now);

    // Mark user activity: resets the idle baseline and re-arms idle events.
    void note_activity(std::int64_t now);

    // Advance to `now` in scene `state`. Returns every event that fires now.
    // Returns empty (and does nothing) while state == TRANSITIONING.
    std::vector<ScheduledEvent> tick(std::int64_t now, const std::string& state);

    // Earliest time the adapter should wake (min interval fireAt / idle deadline),
    // or nullopt when nothing is pending.
    std::optional<std::int64_t> next_wake_at() const;

  private:
    struct QueueEntry { std::string event_id; std::int64_t fire_at; };

    const ScheduledEvent* find(const std::string& id) const;
    std::int64_t jitter_delay(double interval_min) const;
    bool in_cooldown(const ScheduledEvent& e, std::int64_t now) const;
    bool allows_state(const ScheduledEvent& e, const std::string& state) const;
    void rebuild_queue(std::int64_t now);

    Rng                                        rng_;
    std::vector<ScheduledEvent>                events_;
    std::vector<QueueEntry>                    queue_;          // interval, sorted by fire_at
    std::unordered_set<std::string>            idle_triggered_;
    std::unordered_map<std::string, std::int64_t> last_triggered_;  // id -> ms
    std::int64_t                               last_activity_ = 0;
};

}  // namespace ieom
