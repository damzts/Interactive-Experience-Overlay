#pragma once

#include "core/bus.h"
#include "ports/integration.h"

#include <memory>
#include <string>
#include <unordered_map>
#include <vector>

namespace ieom {

// The central orchestrator. Owns the event bus and a registry of named
// integrations. Boot order is derived from declared dependencies + bootPriority
// via a topological sort; shutdown is the reverse of the resolved boot order.
//
// The kernel never talks to clients and never touches I/O directly — adapters
// do that. It only wires integrations and sequences their lifecycle.
class Kernel {
  public:
    Bus& bus() { return bus_; }

    // Register an integration. `after` lists the names of integrations that
    // must boot before this one (a wiring concern, kept out of the integration
    // itself). Throws std::runtime_error on a duplicate name.
    void register_integration(std::shared_ptr<Integration> integration,
                              std::vector<std::string> after = {});

    // Retrieve a registered integration by name, or nullptr if absent.
    Integration* get(const std::string& name) const;

    // Resolve boot order (topological, bootPriority-weighted), then init() all
    // in order, then start() all in order. Throws on unknown deps / cycles.
    void boot();

    // stop() then dispose() every integration in reverse boot order, then clear
    // the bus. Safe to call once after boot().
    void shutdown();

    const std::vector<std::string>& boot_order() const { return boot_order_; }

    // Snapshot of every integration's current lifecycle status, keyed by name.
    std::unordered_map<std::string, ManagerStatus> statuses() const;

  private:
    // Kahn's algorithm. Primary ordering key is bootPriority (lower first);
    // declared dependencies break ties and are validated. Throws on cycles.
    std::vector<std::string> topo_sort() const;

    Bus bus_;
    std::unordered_map<std::string, std::shared_ptr<Integration>> managers_;
    std::unordered_map<std::string, std::vector<std::string>> deps_;  // name -> after[]
    std::vector<std::string> registration_order_;  // for stable tie-breaking
    std::vector<std::string> boot_order_;
};

}  // namespace ieom
