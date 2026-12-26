// Any title and text that a program sends: { title, text }. With `ttl_ms` beside `props` it goes by itself.
import { from } from "../../facts.js";
import * as card from "../../kinds/card.js";

export const kinds = { card };
export default from({ notice: ({ title, text }) => [{ kind: "card", props: { title, text } }] });
