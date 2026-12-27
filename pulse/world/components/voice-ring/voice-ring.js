// @ts-check
// How loud a persona talks, as a circle that swells. What it says is for others to show.
import { from, layered, lookOf, nth } from "../../facts.js";
import * as voice from "../../kinds/voice.js";
import * as ring from "./ring.js";

export const kinds = { ring, voice };

const look = from({
  caption: ({ by, text, who }) => (by === "persona" ? [
    { id: "ring", kind: "ring", props: { nth: nth(who), color: lookOf(who).color } },
    { id: "voice", kind: "voice", z: 1, props: { on: "voice-ring", text } },
  ] : []),
})();

/** @returns {import("../../facts.js").Look} */
export default () => (facts, now) => {
  const { drawn, until } = look(facts, now);
  return { drawn: layered(drawn), until };
};
