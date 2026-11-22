#include "core/persona.h"

#include <catch2/catch_test_macros.hpp>

using ieom::PersonaEventLine;
using ieom::PersonaTriggerMode;
using ieom::render_event_template;
using ieom::select_chat_text;
using ieom::select_event_line;

TEST_CASE("render_event_template resolves fields and tidies whitespace", "[persona]") {
    const nlohmann::json p = {{"user", "bob"}, {"viewers", 42}, {"obj", {{"x", 1}}}};
    REQUIRE(render_event_template("{user} raided with {viewers}!", p) == "bob raided with 42!");
    // unknown + object fields collapse to nothing; whitespace is normalised
    REQUIRE(render_event_template("hi {user}  {missing} {obj} done", p) == "hi bob done");
}

TEST_CASE("trigger mode: all returns the text", "[persona]") {
    REQUIRE(select_chat_text(PersonaTriggerMode::All, "", 0, "  hello  ", 0.0) == "hello");
}

TEST_CASE("trigger mode: keyword requires a case-insensitive hit", "[persona]") {
    REQUIRE(select_chat_text(PersonaTriggerMode::Keyword, "hype", 0, "SO HYPE", 0.0) == "SO HYPE");
    REQUIRE_FALSE(select_chat_text(PersonaTriggerMode::Keyword, "hype", 0, "nope", 0.0).has_value());
}

TEST_CASE("trigger mode: command returns body, empty for bare, nullopt otherwise", "[persona]") {
    REQUIRE(select_chat_text(PersonaTriggerMode::Command, "ask", 0, "!ask what time is it", 0.0)
                == "what time is it");
    REQUIRE(select_chat_text(PersonaTriggerMode::Command, "ask", 0, "!ask", 0.0) == std::string{});
    REQUIRE_FALSE(select_chat_text(PersonaTriggerMode::Command, "ask", 0, "!asking", 0.0).has_value());
}

TEST_CASE("trigger mode: chance uses the roll", "[persona]") {
    REQUIRE(select_chat_text(PersonaTriggerMode::Chance, "", 0.5, "hi", 0.4) == "hi");   // 0.4 < 0.5
    REQUIRE_FALSE(select_chat_text(PersonaTriggerMode::Chance, "", 0.5, "hi", 0.5).has_value());
}

TEST_CASE("select_event_line matches by event and renders the template", "[persona]") {
    std::vector<PersonaEventLine> lines{
        {true, "twitch:raid", "Welcome {from} and the {viewers} raiders!", std::nullopt},
    };
    const nlohmann::json p = {{"from", "streamerX"}, {"viewers", 10}};
    const auto spoken = select_event_line(lines, "twitch:raid", p, 0.0);
    REQUIRE(spoken.has_value());
    REQUIRE(spoken->author == "streamerX");
    REQUIRE(spoken->text == "Welcome streamerX and the 10 raiders!");
}

TEST_CASE("select_event_line honours enabled, chance, and no-match", "[persona]") {
    std::vector<PersonaEventLine> lines{
        {false, "a", "disabled", std::nullopt},
        {true, "b", "fires {user}", 0.5},
    };
    const nlohmann::json p = {{"user", "ann"}};

    REQUIRE_FALSE(select_event_line(lines, "a", p, 0.0).has_value());   // disabled
    REQUIRE_FALSE(select_event_line(lines, "c", p, 0.0).has_value());   // no matching event
    REQUIRE_FALSE(select_event_line(lines, "b", p, 0.9).has_value());   // chance roll fails (0.9 >= 0.5)
    const auto ok = select_event_line(lines, "b", p, 0.1);             // 0.1 < 0.5
    REQUIRE(ok.has_value());
    REQUIRE(ok->author == "ann");
    REQUIRE(ok->text == "fires ann");
}
