#include "core/scheduler.h"

#include <catch2/catch_test_macros.hpp>

#include <string>
#include <vector>

using ieom::ScheduledEvent;
using ieom::SchedulerPolicy;
using ieom::TriggerMode;

namespace {

// Constant RNG = 0.5. With this, jitter is deterministic (midpoint of the
// [0.8,1.2] band => exactly the base interval) and a chance roll fires iff
// chance >= 0.5.
SchedulerPolicy::Rng half() { return [] { return 0.5; }; }

ScheduledEvent interval_event(std::string id, double interval_min, double chance = 1.0,
                              double cooldown_min = 0.0, std::vector<std::string> allowed = {}) {
    ScheduledEvent e;
    e.id = std::move(id);
    e.has_work = true;
    e.trig.enabled = true;
    e.trig.mode = TriggerMode::Interval;
    e.trig.interval_min = interval_min;
    e.trig.chance = chance;
    e.trig.cooldown_min = cooldown_min;
    e.trig.allowed_states = std::move(allowed);
    e.definition = {{"id", e.id}};
    return e;
}

ScheduledEvent idle_event(std::string id, double idle_min, double chance = 1.0) {
    ScheduledEvent e;
    e.id = std::move(id);
    e.has_work = true;
    e.trig.enabled = true;
    e.trig.mode = TriggerMode::Idle;
    e.trig.idle_min = idle_min;
    e.trig.chance = chance;
    e.definition = {{"id", e.id}};
    return e;
}

std::vector<std::string> ids(const std::vector<ScheduledEvent>& v) {
    std::vector<std::string> out;
    for (const auto& e : v) out.push_back(e.id);
    return out;
}

constexpr std::int64_t kMin = 60000;  // ms per minute

}  // namespace

TEST_CASE("interval event fires only at/after its jittered deadline", "[scheduler]") {
    SchedulerPolicy s(half());
    s.reset({interval_event("e1", 5.0)}, 0);         // fireAt = 0 + 5min (rng 0.5)
    REQUIRE(s.next_wake_at() == 5 * kMin);

    REQUIRE(s.tick(1 * kMin, "DESKTOP").empty());    // before deadline
    const auto fired = s.tick(5 * kMin, "DESKTOP");  // at deadline
    REQUIRE(ids(fired) == std::vector<std::string>{"e1"});
    // rescheduled another 5 min out
    REQUIRE(s.next_wake_at() == 10 * kMin);
}

TEST_CASE("fired event carries its definition payload", "[scheduler]") {
    SchedulerPolicy s(half());
    s.reset({interval_event("e1", 5.0)}, 0);
    const auto fired = s.tick(5 * kMin, "DESKTOP");
    REQUIRE(fired.size() == 1);
    REQUIRE(fired[0].definition.at("id") == "e1");
}

TEST_CASE("chance below the RNG draw suppresses firing but still reschedules", "[scheduler]") {
    SchedulerPolicy s(half());
    s.reset({interval_event("e1", 5.0, /*chance=*/0.3)}, 0);
    REQUIRE(s.tick(5 * kMin, "DESKTOP").empty());  // 0.5 <= 0.3 is false
    REQUIRE(s.next_wake_at() == 10 * kMin);        // rescheduled regardless
}

TEST_CASE("cooldown blocks a refire until it elapses", "[scheduler]") {
    SchedulerPolicy s(half());
    s.reset({interval_event("e1", 1.0, /*chance=*/1.0, /*cooldown=*/10.0)}, 0);

    REQUIRE(ids(s.tick(1 * kMin, "DESKTOP")) == std::vector<std::string>{"e1"});  // fires at t=1min
    REQUIRE(s.tick(2 * kMin, "DESKTOP").empty());  // within 10-min cooldown
    REQUIRE(ids(s.tick(12 * kMin, "DESKTOP")) == std::vector<std::string>{"e1"});  // cooldown elapsed
}

TEST_CASE("allowed_states whitelist gates firing by scene", "[scheduler]") {
    SchedulerPolicy s(half());
    s.reset({interval_event("e1", 1.0, 1.0, 0.0, {"LOBBY"})}, 0);

    REQUIRE(s.tick(1 * kMin, "DESKTOP").empty());  // not whitelisted
    REQUIRE(ids(s.tick(2 * kMin, "LOBBY")) == std::vector<std::string>{"e1"});
}

TEST_CASE("TRANSITIONING suppresses all firing", "[scheduler]") {
    SchedulerPolicy s(half());
    s.reset({interval_event("e1", 5.0)}, 0);
    REQUIRE(s.tick(5 * kMin, "TRANSITIONING").empty());
    REQUIRE(ids(s.tick(5 * kMin, "DESKTOP")) == std::vector<std::string>{"e1"});  // not consumed
}

TEST_CASE("idle event fires once after inactivity; activity re-arms it", "[scheduler]") {
    SchedulerPolicy s(half());
    s.reset({idle_event("idle1", 5.0)}, 0);
    REQUIRE(s.next_wake_at() == 5 * kMin);

    REQUIRE(s.tick(3 * kMin, "DESKTOP").empty());                               // still active window
    REQUIRE(ids(s.tick(5 * kMin, "DESKTOP")) == std::vector<std::string>{"idle1"});
    REQUIRE(s.tick(6 * kMin, "DESKTOP").empty());                               // already spent

    s.note_activity(6 * kMin);
    REQUIRE(s.tick(10 * kMin, "DESKTOP").empty());                             // only 4 min idle
    REQUIRE(ids(s.tick(11 * kMin, "DESKTOP")) == std::vector<std::string>{"idle1"});
}

TEST_CASE("next_wake_at returns the earliest of interval and idle deadlines", "[scheduler]") {
    SchedulerPolicy s(half());
    s.reset({interval_event("iv", 5.0), idle_event("id", 2.0)}, 0);
    REQUIRE(s.next_wake_at() == 2 * kMin);  // idle (2 min) beats interval (5 min)
}
