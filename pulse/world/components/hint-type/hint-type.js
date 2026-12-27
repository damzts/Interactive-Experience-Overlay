// @ts-check
// A hint that is typed out letter by letter, stands, and is deleted when it goes.
import { from, news } from "../../facts.js";
import * as typed from "./typed.js";

export const kinds = { typed };
const look = from({ notice: (notice) => [{ kind: "typed", id: "hint", props: news.notice(notice) }] })();

/** There is room for one, the newest. @returns {import("../../facts.js").Look} */
export default () => (facts, now) => {
  const { drawn, until } = look(facts, now);
  return { drawn: drawn.slice(-1), until };
};
