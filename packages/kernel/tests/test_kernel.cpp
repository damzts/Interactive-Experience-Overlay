#include "core/kernel.h"

#include <catch2/catch_test_macros.hpp>
#include <catch2/matchers/catch_matchers_vector.hpp>

#include <memory>
#include <string>
#include <vector>

using ieom::Integration;
using ieom::Kernel;
using ieom::ManagerStatus;

namespace {

// Records lifecycle calls into a shared log, tagged with its name.
class FakeIntegration : public Integration {
  public:
    FakeIntegration(std::string name, std::vector<std::string>& log, int priority = 0)
        : name_(std::move(name)), log_(log), priority_(priority) {}

    std::string name() const override { return name_; }
    int boot_priority() const override { return priority_; }

    void init() override { log_.push_back("init:" + name_); }
    void start() override { log_.push_back("start:" + name_); status_ = ManagerStatus::Running; }
    void stop() override { log_.push_back("stop:" + name_); status_ = ManagerStatus::Stopped; }
    void dispose() override { log_.push_back("dispose:" + name_); }
    ManagerStatus status() const override { return status_; }

  private:
    std::string name_;
    std::vector<std::string>& log_;
    int priority_ = 0;
    ManagerStatus status_ = ManagerStatus::Idle;
};

std::shared_ptr<FakeIntegration> make(std::string name, std::vector<std::string>& log,
                                      int priority = 0) {
    return std::make_shared<FakeIntegration>(std::move(name), log, priority);
}

}  // namespace

TEST_CASE("boot runs all init() before any start(), in dependency order", "[kernel]") {
    std::vector<std::string> log;
    Kernel k;
    // Register out of order; B depends on A, C depends on B.
    k.register_integration(make("C", log), {"B"});
    k.register_integration(make("A", log));
    k.register_integration(make("B", log), {"A"});

    k.boot();

    REQUIRE(k.boot_order() == std::vector<std::string>{"A", "B", "C"});
    REQUIRE(log == std::vector<std::string>{
                       "init:A", "init:B", "init:C",
                       "start:A", "start:B", "start:C"});
}

TEST_CASE("bootPriority orders independent integrations (lower first)", "[kernel]") {
    std::vector<std::string> log;
    Kernel k;
    k.register_integration(make("late", log, 100));
    k.register_integration(make("early", log, -10));
    k.register_integration(make("mid", log, 0));

    k.boot();

    REQUIRE(k.boot_order() == std::vector<std::string>{"early", "mid", "late"});
}

TEST_CASE("shutdown stops then disposes in reverse boot order", "[kernel]") {
    std::vector<std::string> log;
    Kernel k;
    k.register_integration(make("A", log));
    k.register_integration(make("B", log), {"A"});
    k.boot();
    log.clear();

    k.shutdown();

    REQUIRE(log == std::vector<std::string>{
                       "stop:B", "stop:A", "dispose:B", "dispose:A"});
}

TEST_CASE("duplicate registration throws", "[kernel]") {
    std::vector<std::string> log;
    Kernel k;
    k.register_integration(make("dup", log));
    REQUIRE_THROWS(k.register_integration(make("dup", log)));
}

TEST_CASE("unknown dependency throws at boot", "[kernel]") {
    std::vector<std::string> log;
    Kernel k;
    k.register_integration(make("needsGhost", log), {"ghost"});
    REQUIRE_THROWS(k.boot());
}

TEST_CASE("circular dependency throws at boot", "[kernel]") {
    std::vector<std::string> log;
    Kernel k;
    k.register_integration(make("X", log), {"Y"});
    k.register_integration(make("Y", log), {"X"});
    REQUIRE_THROWS(k.boot());
}

TEST_CASE("statuses report running after boot", "[kernel]") {
    std::vector<std::string> log;
    Kernel k;
    k.register_integration(make("A", log));
    k.boot();
    REQUIRE(k.statuses().at("A") == ManagerStatus::Running);
}
