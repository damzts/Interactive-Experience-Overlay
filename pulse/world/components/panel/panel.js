// @ts-check
// One panel for all that the wires tell. It is a small strip while nothing happens. With news it opens: what matters most is large, and
// each other thing is one line below it.
import { fewer, from, layered, news, standing } from "../../facts.js";
import * as voice from "../../kinds/voice.js";
import * as beat from "./beat.js";
import * as item from "./item.js";
import * as lamp from "./lamp.js";
import * as spent from "./spent.js";
import * as surface from "./surface.js";

export const kinds = { beat, item, lamp, spent, surface, voice };
export const parts = ["strip", "news"];

/** So many jobs have room. */
const MOST = 5;
/** What is large if several things are there. The least comes first. */
const FIRST = { question: 0, vote: 1, raid: 2, ended: 3, soon: 4, job: 5, work: 6, notice: 7 };
/** @param {keyof typeof FIRST} what @param {Record<string, any>} props @param {string} [id] */
const tells = (what, props, id) => ({ kind: "item", part: "news", z: FIRST[what], props, ...(id && { id }) });

const look = from({
  crowd: ({ messages }) => [{ kind: "beat", part: "strip", props: { on: "strip", messages } }],
  raid: ({ viewers }) => [tells("raid", { title: `+${viewers}`, tone: "done", large: true })],
  vote: (vote) => [tells("vote", { ...news.vote(vote), rows: standing(vote) })],
  job: (job, id) => [tells(job.state === "done" || job.state === "failed" ? "ended" : "job", news.job(job), `job-${id}`)],
  work: (work, id) => [{ kind: "lamp", part: "strip", z: -2, id: `lamp-${id}` }, ...(work.title ? [tells("work", news.work(work))] : [])],
  usage: ({ cost, tokens }) => [{ kind: "spent", part: "strip", z: 1, props: { text: cost || tokens } }],
  question: ({ title, text, note }) => [tells("question", { title, text, note, tone: "asks" })],
  notice: (notice) => [tells(notice.soon ? "soon" : "notice", news.notice(notice))],
  caption: ({ by, text }) => (by === "persona" ? [{ kind: "voice", part: "strip", props: { on: "strip", text } }] : []),
})();

/** @returns {import("../../facts.js").Look} */
export default () => (facts, now) => {
  const { drawn, until } = look(fewer(facts, MOST), now);
  const first = drawn.find((one) => one.part === "news");
  for (const one of drawn) if (one.kind === "item") one.props = { ...one.props, small: one !== first };
  return { drawn: layered([{ id: "surface", kind: "surface", part: "strip", z: 0, props: {} }, ...drawn]), until };
};
