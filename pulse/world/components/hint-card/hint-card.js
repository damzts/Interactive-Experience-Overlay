// One thing that viewers can do.
import { from, news } from "../../facts.js";
import * as card from "../../kinds/card.js";

export const kinds = { card };
export default from({ notice: (notice) => [{ kind: "card", props: news.notice(notice) }] });
