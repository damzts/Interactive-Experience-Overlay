// @ts-check
// A display of round lamps. What is short is lit on it: a ring for each message, a raid, the columns of a vote, how far a job is, the
// voice. What has to be read is text below it.
import { fewer, layered, news, show, standing } from "../../facts.js";
import * as voice from "../../kinds/voice.js";
import * as grid from "./grid.js";
import * as item from "./item.js";

export const kinds = { grid, item, voice };
export const parts = ["screen", "plate"];

/** So many jobs have a row of lamps. */
const MOST = 2;
/** What is large if several things are there. The least comes first. */
const FIRST = { question: 0, vote: 1, ended: 2, soon: 3, job: 4, work: 5, notice: 6 };
/** Text below the display. @param {keyof typeof FIRST} what @param {Record<string, any>} props */
const tells = (what, props) => ({ kind: "item", part: "plate", z: FIRST[what], props: { of: what, ...props } });
/** Something on the display. All of these become one picture. @param {string} what @param {Record<string, any>} props */
const lit = (what, props) => ({ kind: "grid", part: what, props });
const ends = (/** @type {string} */ state) => state === "done" || state === "failed";

/** @type {import("../../facts.js").Table} */
const FACTS = {
  crowd: ({ messages }) => [lit("crowd", { messages: Number(messages) || 0 })],
  raid: ({ viewers }) => (viewers > 0 ? [lit("raid", { viewers: Number(viewers) })] : []),
  vote: (vote) => [
    lit("vote", { state: vote.state, answers: standing(vote).map(({ call, count }) => ({ call: String(call), count: Number(count) || 0 })) }),
    // Each lamp column has its call, so the text only has to say what that stands for.
    tells("vote", { ...news.vote(vote), ...(vote.state === "open" && { text: "", rows: standing(vote) }) }),
  ],
  job: (job, id) => [
    lit("job", { id, who: String(job.who ?? ""), state: job.state, used: typeof job.used === "number" ? Math.min(1, Math.max(0, job.used)) : null }),
    // How many others there are is only a number.
    ...(job.what ? [tells(ends(job.state) ? "ended" : "job", news.job(job))] : []),
  ],
  work: (work) => [lit("work", {}), ...(work.title ? [tells("work", news.work(work))] : [])],
  usage: ({ cost, tokens }) => [lit("usage", { text: String(cost || tokens || "") })],
  question: ({ title, text, note }) => [tells("question", { title, text, note, tone: "asks" })],
  notice: (notice) => [tells(notice.soon ? "soon" : "notice", news.notice(notice))],
  caption: ({ by, text }) => (by === "persona" ? [{ kind: "voice", part: "screen", props: { on: "lamps", text } }] : []),
};

/** @returns {import("../../facts.js").Look} */
export default () => (facts) => {
  const all = fewer(facts, MOST).flatMap((fact) => show(FACTS, fact));
  // Without anything to tell there is no display. Where Twitch is on, there is always the crowd.
  if (!all.length) return { drawn: [], until: Infinity };
  const lamps = all.filter(({ kind }) => kind === "grid"), rest = layered(all.filter(({ kind }) => kind !== "grid"));
  const last = (/** @type {string} */ part) => lamps.findLast((one) => one.part === part);
  const raid = last("raid"), first = rest.find(({ kind }) => kind === "item");
  for (const one of rest) if (one.kind === "item") one.props.small = one !== first;
  const props = {
    messages: last("crowd")?.props.messages,
    raid: raid && { id: raid.id, viewers: raid.props.viewers, live: Boolean(raid.live) },
    vote: last("vote")?.props,
    jobs: lamps.filter(({ part }) => part === "job").map((one) => one.props),
    work: Boolean(last("work")),
    usage: last("usage")?.props.text ?? "",
    wide: Boolean(first),
  };
  return { drawn: [{ id: "grid", kind: "grid", part: "screen", z: 0, props }, ...rest], until: Infinity };
};
