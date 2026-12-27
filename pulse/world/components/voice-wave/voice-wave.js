// @ts-check
// How loud a persona talks, as a line that swings. What it says is for others to show.
import { from, layered, lookOf, nth } from "../../facts.js";
import * as voice from "../../kinds/voice.js";
import * as wave from "./wave.js";

export const kinds = { voice, wave };

const look = from({
  caption: ({ by, text, who }) => (by === "persona" ? [
    { id: "wave", kind: "wave", props: { nth: nth(who), color: lookOf(who).color } },
    { id: "voice", kind: "voice", z: 1, props: { on: "voice-wave", text } },
  ] : []),
})();

/** @returns {import("../../facts.js").Look} */
export default () => (facts, now) => {
  const { drawn, until } = look(facts, now);
  return { drawn: layered(drawn), until };
};
