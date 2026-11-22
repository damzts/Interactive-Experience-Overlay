#pragma once

#include <string>

namespace ieom {

// Lifecycle state of an integration, for diagnostics / health checks.
enum class ManagerStatus { Idle, Running, Stopped, Error };

inline const char* to_string(ManagerStatus s) {
    switch (s) {
        case ManagerStatus::Idle:    return "idle";
        case ManagerStatus::Running: return "running";
        case ManagerStatus::Stopped: return "stopped";
        case ManagerStatus::Error:   return "error";
    }
    return "unknown";
}

// Uniform lifecycle contract every kernel integration implements. This is the
// plug-in seam: the Kernel knows nothing about a concrete integration beyond
// this interface, so new ones (a new chat source, a new output bridge) drop in
// without touching the core. C++ analogue of the TS `Manager` interface.
//
//   init() -> start() -> (running) -> stop() -> dispose()
//
// The Kernel calls these in dependency order during boot(), and in reverse
// during shutdown().
class Integration {
  public:
    virtual ~Integration() = default;

    // Unique registry name. Also referenced by other integrations' depends_on().
    virtual std::string name() const = 0;

    // Lower boots first (default 0). Primary sort key; the `after` dependencies
    // declared at registration break ties and are validated. Intrinsic to the
    // integration — unlike deps, which are a wiring concern of the composition root.
    virtual int boot_priority() const { return 0; }

    virtual void init() {}
    virtual void start() {}
    virtual void stop() {}
    virtual void dispose() {}

    virtual ManagerStatus status() const = 0;
};

}  // namespace ieom
