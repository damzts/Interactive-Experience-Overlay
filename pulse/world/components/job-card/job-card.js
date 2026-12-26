// A session or a task, from its start to its result.
import { from, news } from "../../facts.js";
import * as card from "../../kinds/card.js";

export const kinds = { card };
export default from({ job: (job) => [{ kind: "card", props: news.job(job) }] });
