#pragma once

#include <string>

namespace ieom::protocol {

// Allowlist of bus events forwarded to clients as `ev:<event>`. Everything
// else stays internal to the kernel. This is the one place that decides what
// crosses the wire — mirrors the TS KernelSignalMap/isPublicKernelSignal seam.
bool is_public_signal(const std::string& event);

}  // namespace ieom::protocol
