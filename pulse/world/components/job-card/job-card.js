// A session or a task, from its start to its result.
import { fewer, from, news } from "../../facts.js";
import * as card from "../../kinds/card.js";

export const kinds = { card };
/** So many have room, each on one line. */
const MOST = 5;
const look = from({ job: (job) => [{ kind: "card", props: news.job(job) }] })();
export default () => (facts) => look(fewer(facts, MOST));
