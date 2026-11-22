#include "core/runtime_state.h"

#include <algorithm>
#include <chrono>

namespace ieom {

namespace {
std::int64_t now_ms() {
    using namespace std::chrono;
    return duration_cast<milliseconds>(system_clock::now().time_since_epoch()).count();
}
}  // namespace

void RuntimeStateStore::toggle_widget(const std::string& id) {
    if (!open_widget_ids_.insert(id).second) open_widget_ids_.erase(id);
}

void RuntimeStateStore::sync_open_widgets(const std::vector<std::string>& ids) {
    open_widget_ids_.clear();
    open_widget_ids_.insert(ids.begin(), ids.end());
}

nlohmann::json RuntimeStateStore::snapshot() const {
    // Sort open widget ids for a deterministic snapshot.
    std::vector<std::string> open(open_widget_ids_.begin(), open_widget_ids_.end());
    std::sort(open.begin(), open.end());

    nlohmann::json presentation = nlohmann::json::object();
    for (const auto& [key, value] : presentation_) presentation[key] = value;

    return {
        {"widget", {{"openWidgetIds", open}, {"presentation", presentation}}},
        {"overlay", {{"currentScene", current_scene_},
                     {"transitionInProgress", transition_in_progress_},
                     {"overlayConnected", overlay_connected_}}},
        {"capturedAt", now_ms()},
    };
}

}  // namespace ieom
