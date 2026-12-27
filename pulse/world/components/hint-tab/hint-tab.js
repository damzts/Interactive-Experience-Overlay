// @ts-check
// A hint on a flat tab that slides out from the side: its title is the coloured end, and the text is on the rest.
import { from, news } from "../../facts.js";
import * as tab from "./tab.js";

export const kinds = { tab };
const look = from({ notice: (notice) => [{ kind: "tab", id: "hint", props: news.notice(notice) }] })();

/** There is room for one, the newest. @returns {import("../../facts.js").Look} */
export default () => (facts, now) => {
  const { drawn, until } = look(facts, now);
  return { drawn: drawn.slice(-1), until };
};
