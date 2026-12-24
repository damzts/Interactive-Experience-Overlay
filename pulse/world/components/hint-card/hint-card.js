// One thing that viewers can do.
import { from } from "../../facts.js";
import * as card from "../../kinds/card.js";

export const kinds = { card };
export default from({
  notice: ({ title, text, soon }) => [{ kind: "card", props: { title, text, tone: soon ? "asks" : "working" } }],
});
