// A session or a task, from its start to its result.
import { from } from "../../facts.js";
import * as card from "../../kinds/card.js";

export const kinds = { card };
export default from({
  job: ({ who, what, note, state, read_seconds }) => [
    { kind: "card", props: { title: who, text: what, note, tone: state === "starting" ? "working" : state, scroll_seconds: read_seconds } },
  ],
});
