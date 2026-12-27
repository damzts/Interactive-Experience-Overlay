// @ts-check
// A round instrument for all that the wires tell. Messages circle the core, a vote is a ring in parts, and each job is a ring that
// fills. The words stand beside it, each with a small picture of its ring.
import { fewer, from, layered, news, standing } from "../../facts.js";
import * as voice from "../../kinds/voice.js";
import * as core from "./core.js";
import * as motes from "./motes.js";
import * as plate from "./plate.js";
import * as ring from "./ring.js";

export const kinds = { core, motes, plate, ring, voice };
export const parts = ["words", "round"];

/** So many jobs have a ring, from the core outwards. */
const RINGS = [41, 51, 61];
const VOTE = { r: 72, wide: 10 };
/** What is large if several things are there. The least comes first. */
const FIRST = { question: 0, vote: 1, ended: 2, soon: 3, job: 4, work: 5, notice: 6 };
/** @param {keyof typeof FIRST} what @param {Record<string, any>} props @param {string} [id] */
const words = (what, props, id) => ({ kind: "plate", part: "words", z: FIRST[what], props, ...(id && { id }) });

/** Where each answer is on the ring. One without a vote has a little of it too, so that it can be seen.
 * @param {{ count: number, won: boolean }[]} answers @param {string} state */
export function shares(answers, state) {
  const sizes = answers.map(({ count, won }) => (state === "open" ? count + 0.2 : Number(won)));
  const all = sizes.reduce((sum, one) => sum + one, 0) || 1;
  let from = 0;
  return sizes.map((size, i) => {
    const arc = { from, part: size / all, nth: i % 4 };
    from += arc.part;
    return arc;
  });
}

const look = from({
  vote(vote) {
    const arcs = shares(vote.answers, vote.state);
    return [
      { kind: "ring", part: "round", z: 1, id: "ring-vote", props: { ...VOTE, state: vote.state, arcs } },
      words("vote", { ...news.vote(vote), rows: standing(vote).map((one) => ({ ...one, arc: arcs[one.at - 1] })) }),
    ];
  },
  job(job, id) {
    const ended = job.state === "done" || job.state === "failed", used = typeof job.used === "number" ? Math.min(1, Math.max(0, job.used)) : null;
    return [
      { kind: "ring", part: "round", z: 1, id: `ring-${id}`, props: { state: job.state, wide: 6, turns: !ended && used === null, arcs: [{ from: 0, part: job.state === "done" ? 1 : used ?? 0.2 }] } },
      words(ended ? "ended" : "job", news.job(job), `job-${id}`),
    ];
  },
  work: (work) => (work.title ? [words("work", { ...news.work(work), core: true })] : []),
  question: ({ title, text, note }) => [words("question", { title, text, note, tone: "asks", core: true })],
  notice: (notice) => [words(notice.soon ? "soon" : "notice", { ...news.notice(notice), core: true })],
  caption: ({ by, text }) => (by === "persona" ? [{ kind: "voice", part: "round", id: "voice", props: { on: "core", text } }] : []),
})();

/** @returns {import("../../facts.js").Look} */
export default () => {
  /** The ring of each job. It keeps it until it goes. @type {Map<string, number>} */
  let slots = new Map();
  return (facts, now) => {
    const last = (/** @type {string} */ kind) => facts.findLast((fact) => fact.kind === kind);
    const { drawn, until } = look(fewer(facts, RINGS.length), now);
    const mine = drawn.filter(({ kind, id }) => kind === "ring" && id !== "ring-vote").map(({ id }) => id.slice(5));
    slots = new Map([...slots].filter(([id]) => mine.includes(id)));
    for (const id of mine) if (!slots.has(id)) slots.set(id, RINGS.findIndex((_, i) => ![...slots.values()].includes(i)));

    const first = drawn.reduce((/** @type {typeof drawn[0] | undefined} */ best, one) => (one.kind === "plate" && (!best || one.z < best.z) ? one : best), undefined);
    for (const one of drawn) {
      if (one.kind === "plate") one.props = { ...one.props, small: one !== first, slot: slots.get(one.id.replace(/^job-/, "")) };
      if (one.kind === "ring" && one.id !== "ring-vote") one.props.r = RINGS[slots.get(one.id.slice(5)) ?? 0];
    }
    const raid = last("raid"), used = last("usage")?.props, viewers = Number(raid?.props.viewers) || 0;
    const large = viewers ? `+${viewers}` : String(used?.cost || used?.tokens || "");
    const small = !viewers && used?.cost ? String(used.tokens ?? "") : "";
    const round = { part: "round", z: 0 };
    return { until, drawn: layered([
      { ...round, id: "motes", kind: "motes", props: { messages: Number(last("crowd")?.props.messages ?? NaN), raid: viewers ? raid?.id : "", viewers } },
      { ...round, id: "core", kind: "core", props: { large, small, raid: viewers > 0, works: Boolean(last("work")) } },
      ...drawn,
    ]) };
  };
};
