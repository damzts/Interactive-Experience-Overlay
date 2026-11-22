#include "core/scene.h"

namespace ieom {

TransitionResult SceneManager::transition(const std::string& target,
                                          nlohmann::json exit, nlohmann::json intro) {
    if (target == state::Transitioning) {
        return {false, "Cannot navigate to TRANSITIONING state"};
    }
    if (current_ == target) {
        return {false, "Already in " + target};
    }

    previous_ = current_;
    current_  = target;

    bus_.emit("scene:changed", nlohmann::json{{"from", previous_}, {"to", current_}});
    bus_.emit("transition:start", nlohmann::json{{"from", previous_},
                                                 {"to", current_},
                                                 {"exit", std::move(exit)},
                                                 {"intro", std::move(intro)}});
    return {true, ""};
}

void SceneManager::force_state(const std::string& target) {
    previous_ = current_;
    current_  = target;
    bus_.emit("scene:changed", nlohmann::json{{"from", previous_}, {"to", current_}});
}

void SceneManager::trigger_overlay(nlohmann::json payload) {
    bus_.emit("overlay:trigger", std::move(payload));
}

}  // namespace ieom
