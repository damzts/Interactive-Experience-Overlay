// @ts-check
// What is going on, on one line: each fact is an item, and they follow each other in the order in which they came.
import { fewer, from, news, standing } from "../../facts.js";
import * as line from "./line.js";

export const kinds = { line };

/** So many jobs have a place of their own. */
const MOST = 5;
/** @type {Record<string, string>} */
const MARKS = { working: "▸", asks: "?", done: "✓", failed: "✕" };
/** Without the notes of the cards: they change all the time, and each change would push what follows.
 * @param {Record<string, any>} said @param {string} [mark] */
const item = ({ title, text, tone }, mark = MARKS[tone]) => [{ kind: "item", props: { mark, title, text, tone } }];

/** @param {any} vote */
const counts = (vote) => standing(vote).map(({ call, text, count }) => `${call} ${text} ${count}`).join("  ·  ");

const look = from({
  job: (job) => item(news.job(job)),
  vote: (vote) => item(vote.state === "open" ? { title: vote.question, text: counts(vote), tone: "asks" } : news.vote(vote)),
  notice: (notice) => item(news.notice(notice), "!"),
  raid: ({ viewers }) => item({ title: `+${viewers}`, tone: "done" }, "»"),
  now: ({ text }) => (text ? item({ text, tone: "host" }, "●") : []),
})();

/** @returns {import("../../facts.js").Look} */
export default () => (facts, now) => {
  const { drawn, until } = look(fewer(facts, MOST), now);
  const items = drawn.map(({ id, props }) => ({ id, ...props }));
  return { drawn: items.length ? [{ id: "line", kind: "line", z: 0, props: { items } }] : [], until };
};
