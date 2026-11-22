#include "core/ambiance.h"

#include <catch2/catch_test_macros.hpp>

#include <deque>
#include <string>
#include <vector>

using ieom::AmbianceCandidate;
using ieom::pick_weighted_action;
using ieom::should_trigger;

namespace {

// RNG that yields a queued sequence of draws, then 0 once exhausted.
struct QueueRng {
    std::deque<double> draws;
    double operator()() {
        if (draws.empty()) return 0.0;
        double v = draws.front();
        draws.pop_front();
        return v;
    }
};

AmbianceCandidate cand(std::string id, std::string action = "interact") {
    return AmbianceCandidate{std::move(id), std::move(action), std::nullopt};
}

}  // namespace

TEST_CASE("should_trigger honours bounds and roll", "[ambiance]") {
    REQUIRE_FALSE(should_trigger(0.0, 0.0));
    REQUIRE(should_trigger(1.0, 0.99));
    REQUIRE(should_trigger(0.5, 0.49));
    REQUIRE_FALSE(should_trigger(0.5, 0.5));
}

TEST_CASE("pick returns nullopt for empty and the sole candidate for one", "[ambiance]") {
    QueueRng rng;
    REQUIRE_FALSE(pick_weighted_action({}, 1000, {}, std::nullopt, 0, std::ref(rng)).has_value());

    const auto one = pick_weighted_action({cand("solo")}, 1000, {}, std::nullopt, 0, std::ref(rng));
    REQUIRE(one.has_value());
    REQUIRE(one->widget_id == "solo");
}

TEST_CASE("final draw selects along the cumulative weight", "[ambiance]") {
    // Two candidates, no prior actions: age = now = gap => base weight 1.0 each.
    // Jitter draws are 0 so weights stay [1,1], total 2.
    std::vector<AmbianceCandidate> cs{cand("a"), cand("b")};

    // target = 0.4 * 2 = 0.8 -> within first bucket -> "a"
    QueueRng low{{0.0, 0.0, 0.4}};
    REQUIRE(pick_weighted_action(cs, 1000, {}, std::nullopt, 1000, std::ref(low))->widget_id == "a");

    // target = 0.6 * 2 = 1.2 -> past first bucket -> "b"
    QueueRng high{{0.0, 0.0, 0.6}};
    REQUIRE(pick_weighted_action(cs, 1000, {}, std::nullopt, 1000, std::ref(high))->widget_id == "b");
}

TEST_CASE("the most-recent widget is penalised (0.2x) in weighting", "[ambiance]") {
    std::vector<AmbianceCandidate> cs{cand("a"), cand("b")};
    // last widget = "a" -> weight_a = 1.0 * 0.2 = 0.2, weight_b = 1.0; total 1.2.
    // target = 0.5 * 1.2 = 0.6 -> past bucket a (0.2) -> picks "b".
    QueueRng rng{{0.0, 0.0, 0.5}};
    const auto picked = pick_weighted_action(cs, 1000, {}, std::string{"a"}, 1000, std::ref(rng));
    REQUIRE(picked->widget_id == "b");
}

TEST_CASE("history buffer keeps newest-first and caps at the limit", "[ambiance]") {
    ieom::AmbianceHistoryBuffer buf;
    for (int i = 0; i < 12; ++i) {
        buf.record("open", "msg" + std::to_string(i), nlohmann::json::object(), i);
    }
    REQUIRE(buf.get().size() == ieom::AmbianceHistoryBuffer::kLimit);
    REQUIRE(buf.get().front().at("message") == "msg11");  // newest first
    REQUIRE(buf.get().back().at("message") == "msg2");     // oldest retained

    REQUIRE(buf.clear());
    REQUIRE(buf.get().empty());
    REQUIRE_FALSE(buf.clear());  // already empty
}

TEST_CASE("history record merges metadata and stamps id/timestamp/type", "[ambiance]") {
    ieom::AmbianceHistoryBuffer buf;
    const auto e = buf.record("interact", "poked chat", nlohmann::json{{"widgetId", "chat"}}, 42);
    REQUIRE(e.at("type") == "interact");
    REQUIRE(e.at("message") == "poked chat");
    REQUIRE(e.at("widgetId") == "chat");
    REQUIRE(e.at("timestamp") == 42);
    REQUIRE(e.at("id").get<std::string>().rfind("ambiance-history-42-", 0) == 0);
}
