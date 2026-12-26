// What Claude thinks about, and under it what was used so far.
import { from, news } from "../../facts.js";
import * as card from "../../kinds/card.js";

export const kinds = { card };
export default from({
  work: (work) => (work.title ? [{ kind: "card", props: news.work(work) }] : []),
  usage: ({ title, text }) => [{ kind: "card", z: 1, props: { title, text } }],
});
