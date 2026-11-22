#include "protocol/public_signals.h"

#include <unordered_set>

namespace ieom::protocol {

namespace {
const std::unordered_set<std::string> kExact = {
    "chat:message",
    "chat:connected",
    "show:step",
    "persona:speak",
};

bool has_prefix(const std::string& s, const std::string& prefix) {
    return s.size() >= prefix.size() && s.compare(0, prefix.size(), prefix) == 0;
}
}  // namespace

bool is_public_signal(const std::string& event) {
    if (kExact.count(event) != 0) return true;
    return has_prefix(event, "twitch:") || has_prefix(event, "audio:");
}

}  // namespace ieom::protocol
