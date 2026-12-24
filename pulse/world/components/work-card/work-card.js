// What Claude thinks about, and under it what was used so far.
import { from } from "../../facts.js";
import * as card from "../../kinds/card.js";

export const kinds = { card };
export default from({
  work: ({ title, text, note }) => (title ? [{ kind: "card", props: { title, text, note, tone: "working" } }] : []),
  usage: ({ title, text }) => [{ kind: "card", z: 1, props: { title, text } }],
});
