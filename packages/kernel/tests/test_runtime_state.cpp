#include "core/runtime_state.h"

#include <catch2/catch_test_macros.hpp>

using ieom::RuntimeStateStore;

TEST_CASE("defaults: DESKTOP scene, disconnected, no widgets", "[runtime]") {
    RuntimeStateStore rs;
    REQUIRE(rs.current_scene() == "DESKTOP");
    REQUIRE_FALSE(rs.overlay_connected());
    REQUIRE(rs.open_widget_ids().empty());
    REQUIRE_FALSE(rs.overlay_conn_id().has_value());
}

TEST_CASE("widget open/close/toggle/sync", "[runtime]") {
    RuntimeStateStore rs;
    rs.open_widget("music");
    REQUIRE(rs.is_widget_open("music"));
    rs.close_widget("music");
    REQUIRE_FALSE(rs.is_widget_open("music"));

    rs.toggle_widget("chat");
    REQUIRE(rs.is_widget_open("chat"));
    rs.toggle_widget("chat");
    REQUIRE_FALSE(rs.is_widget_open("chat"));

    rs.sync_open_widgets({"a", "b", "c"});
    REQUIRE(rs.open_widget_ids().size() == 3);
    REQUIRE(rs.is_widget_open("b"));
}

TEST_CASE("simulation metrics increment and reset", "[runtime]") {
    RuntimeStateStore rs;
    rs.increment_accepted();
    rs.increment_accepted();
    rs.increment_rejected();
    REQUIRE(rs.accepted_simulated_toggles() == 2);
    REQUIRE(rs.rejected_simulated_toggles() == 1);
    rs.reset_simulation_metrics();
    REQUIRE(rs.accepted_simulated_toggles() == 0);
    REQUIRE(rs.rejected_simulated_toggles() == 0);
}

TEST_CASE("snapshot reflects scene, widgets (sorted) and presentation", "[runtime]") {
    RuntimeStateStore rs;
    rs.set_current_scene("LOBBY");
    rs.set_overlay_connected(true);
    rs.sync_open_widgets({"zed", "alpha"});
    rs.set_presentation_state("startMenu", nlohmann::json{{"open", true}});

    const auto snap = rs.snapshot();
    REQUIRE(snap.at("overlay").at("currentScene") == "LOBBY");
    REQUIRE(snap.at("overlay").at("overlayConnected") == true);
    REQUIRE(snap.at("widget").at("openWidgetIds") == nlohmann::json::array({"alpha", "zed"}));
    REQUIRE(snap.at("widget").at("presentation").at("startMenu").at("open") == true);
    REQUIRE(snap.contains("capturedAt"));
}
