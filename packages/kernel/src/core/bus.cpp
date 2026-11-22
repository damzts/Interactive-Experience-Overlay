#include "core/bus.h"

#include <chrono>

namespace ieom {

namespace {
std::int64_t now_ms() {
    using namespace std::chrono;
    return duration_cast<milliseconds>(system_clock::now().time_since_epoch()).count();
}
}  // namespace

Bus::Subscription Bus::on(const std::string& event, Handler handler) {
    const Subscription token = next_token_++;
    named_[event].push_back(NamedSub{token, std::move(handler)});
    return token;
}

Bus::Subscription Bus::on_any(AnyHandler handler) {
    const Subscription token = next_token_++;
    any_.emplace_back(token, std::move(handler));
    return token;
}

void Bus::off(Subscription token) {
    for (auto it = named_.begin(); it != named_.end(); ++it) {
        auto& subs = it->second;
        for (auto s = subs.begin(); s != subs.end(); ++s) {
            if (s->token == token) {
                subs.erase(s);
                return;
            }
        }
    }
    for (auto a = any_.begin(); a != any_.end(); ++a) {
        if (a->first == token) {
            any_.erase(a);
            return;
        }
    }
}

void Bus::emit(const std::string& event, nlohmann::json payload,
               std::optional<std::string> source) {
    BusFrame frame{event, std::move(payload), std::move(source), now_ms(), ++seq_};

    // Deliver to named subscribers. Iterate over a copy of the handler list so
    // a handler that subscribes/unsubscribes during dispatch cannot invalidate
    // our iterator (matching EventEmitter's snapshot semantics).
    if (auto it = named_.find(event); it != named_.end()) {
        const auto subs = it->second;
        for (const auto& s : subs) s.handler(frame.payload);
    }

    const auto observers = any_;
    for (const auto& [token, handler] : observers) handler(frame);
}

void Bus::clear() {
    named_.clear();
    any_.clear();
}

}  // namespace ieom
