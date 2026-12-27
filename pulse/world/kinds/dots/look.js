// @ts-check
// A display of round lamps. What is short is lit on it: a ring for each message, a raid, the columns of a vote, how far a job is, a name,
// the voice. What has to be read is text below it.
import { fewer, layered, news, show, standing } from "../../facts.js";
import { only } from "../news.js";
import * as voice from "../voice.js";
import * as grid from "./grid.js";
import * as item from "./item.js";
import { NAMES } from "./paint.js";

export const kinds = { grid, item, voice };
export const parts = ["screen", "plate"];

/** So many jobs have a row of lamps. */
const MOST = 2;
/** What is large if several jobs are there: one that has ended. @type {Record<string, number>} */
const FIRST = { ended: 0, job: 1 };
/** The places of some colours in paint.js. */
const ACCENT = 0, SPARK = 1, ASKS = 2, DONE = 3;
/** Text below the display. @param {string} what @param {Record<string, any>} props */
const tells = (what, props) => ({ kind: "item", part: "plate", z: FIRST[what] ?? 0, props: { of: what, ...props } });
/** Something on the display. All of these become one picture. @param {string} what @param {Record<string, any>} props */
const lit = (what, props) => ({ kind: "grid", part: what, props });
const ends = (/** @type {string} */ state) => state === "done" || state === "failed";

/** What is told in letters of lamps, with the rest of it below. @param {string} what @param {Record<string, any>} props @param {number} tone */
const titled = (what, { title, ...props }, tone) => [lit("title", { title: String(title ?? ""), tone }), ...(props.text || props.note ? [tells(what, props)] : [])];

/** @param {string} name What a voice calls the lamps. @returns {import("../../facts.js").Table} */
const table = (name) => ({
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
  work: (work) => [lit("work", {}), ...(work.title ? titled("work", news.work(work), SPARK) : [])],
  usage: ({ cost, tokens }) => [lit("usage", { text: String(cost || tokens || "") })],
  question: ({ title, text, note }) => titled("question", { title, text, note, tone: "asks" }, ASKS),
  notice: (notice) => titled("notice", news.notice(notice), notice.soon ? ASKS : ACCENT),
  card: (card) => (card.of === "person" ? [lit("person", { name: String(card.name ?? ""), does: card.does })]
    : card.of === "line" ? [tells("line", card)] : titled(card.of, card, card.of === "now" ? DONE : ACCENT)),
  caption: ({ by, text }) => (by === "persona" ? [{ kind: "voice", part: "screen", props: { on: name, text } }] : []),
});

/** @param {import("../news.js").Role} role */
export const dots = (role) => only(role, () => look(`dots-${role}`, role));

/** @param {string} name @param {import("../news.js").Role} role @returns {import("../../facts.js").Look} */
const look = (name, role) => (facts) => {
  const all = fewer(facts, MOST).flatMap((fact) => show(table(name), fact)).filter(({ kind, part }) => role !== "crowd" || (kind === "grid" && part !== "title"));
  // Without anything to tell there is no display.
  if (!all.length) return { drawn: [], until: Infinity };
  const lamps = all.filter(({ kind }) => kind === "grid"), rest = layered(all.filter(({ kind }) => kind !== "grid"));
  const last = (/** @type {string} */ part) => lamps.findLast((one) => one.part === part);
  const raid = last("raid"), first = rest.find(({ kind }) => kind === "item");
  for (const one of rest) if (one.kind === "item") one.props.small = role === "job" && one !== first;
  const props = {
    name, bare: role === "raid" || role === "vote" || role === "job", small: role === "crowd" || role === "raid",
    messages: last("crowd")?.props.messages,
    raid: raid && { id: raid.id, viewers: raid.props.viewers, live: Boolean(raid.live) },
    vote: last("vote")?.props,
    jobs: lamps.filter(({ part }) => part === "job").map((one) => one.props),
    work: Boolean(last("work")),
    usage: last("usage")?.props.text ?? "",
    title: last("title")?.props.title ?? "", tone: last("title")?.props.tone ?? 0,
    ...(role === "cast" && { cast: lamps.filter(({ part }) => part === "person").map((one) => one.props).slice(0, NAMES) }),
  };
  return { drawn: [...(role === "chat" ? [] : [{ id: "grid", kind: "grid", part: "screen", z: 0, props }]), ...rest], until: Infinity };
};
