#include "core/kernel.h"

#include <algorithm>
#include <stdexcept>

namespace ieom {

void Kernel::register_integration(std::shared_ptr<Integration> integration,
                                  std::vector<std::string> after) {
    const std::string name = integration->name();
    if (managers_.count(name) != 0) {
        throw std::runtime_error("[kernel] integration '" + name + "' is already registered");
    }
    managers_.emplace(name, std::move(integration));
    deps_.emplace(name, std::move(after));
    registration_order_.push_back(name);
}

Integration* Kernel::get(const std::string& name) const {
    auto it = managers_.find(name);
    return it == managers_.end() ? nullptr : it->second.get();
}

std::vector<std::string> Kernel::topo_sort() const {
    std::unordered_map<std::string, int> in_degree;
    std::unordered_map<std::string, std::vector<std::string>> dependents;  // pred -> [successors]

    for (const auto& name : registration_order_) {
        in_degree[name] = 0;
        dependents[name];  // ensure key exists
    }

    for (const auto& name : registration_order_) {
        for (const auto& pred : deps_.at(name)) {
            if (managers_.count(pred) == 0) {
                throw std::runtime_error("[kernel] '" + name +
                                         "' declares dependency on unknown integration '" + pred + "'");
            }
            dependents[pred].push_back(name);
            in_degree[name] += 1;
        }
    }

    // Order ready nodes by bootPriority (lower first), then registration order
    // for a deterministic tie-break.
    auto priority_of = [&](const std::string& n) { return managers_.at(n)->boot_priority(); };
    auto reg_index = [&](const std::string& n) {
        return std::find(registration_order_.begin(), registration_order_.end(), n) -
               registration_order_.begin();
    };
    auto less = [&](const std::string& a, const std::string& b) {
        if (priority_of(a) != priority_of(b)) return priority_of(a) < priority_of(b);
        return reg_index(a) < reg_index(b);
    };

    std::vector<std::string> ready;
    for (const auto& name : registration_order_) {
        if (in_degree[name] == 0) ready.push_back(name);
    }
    std::sort(ready.begin(), ready.end(), less);

    std::vector<std::string> order;
    order.reserve(registration_order_.size());

    while (!ready.empty()) {
        const std::string node = ready.front();
        ready.erase(ready.begin());
        order.push_back(node);

        auto succ = dependents.at(node);
        std::sort(succ.begin(), succ.end(), less);
        for (const auto& dep : succ) {
            if (--in_degree[dep] == 0) {
                // Insert keeping `ready` sorted by `less`.
                auto pos = std::upper_bound(ready.begin(), ready.end(), dep, less);
                ready.insert(pos, dep);
            }
        }
    }

    if (order.size() != registration_order_.size()) {
        throw std::runtime_error("[kernel] circular dependency detected in integration boot graph");
    }
    return order;
}

void Kernel::boot() {
    boot_order_ = topo_sort();
    for (const auto& name : boot_order_) managers_.at(name)->init();
    for (const auto& name : boot_order_) managers_.at(name)->start();
}

void Kernel::shutdown() {
    for (auto it = boot_order_.rbegin(); it != boot_order_.rend(); ++it) managers_.at(*it)->stop();
    for (auto it = boot_order_.rbegin(); it != boot_order_.rend(); ++it) managers_.at(*it)->dispose();
    bus_.clear();
}

std::unordered_map<std::string, ManagerStatus> Kernel::statuses() const {
    std::unordered_map<std::string, ManagerStatus> out;
    for (const auto& [name, m] : managers_) out[name] = m->status();
    return out;
}

}  // namespace ieom
