// @ts-check
// A round instrument. Messages circle the core, a vote is a ring in parts, and each job is a ring that fills. The words stand beside it, each with a small picture of its ring.
import { fewer, from, layered, news, standing } from "../../facts.js";
import { only } from "../news.js";
import * as person from "../person.js";
import * as voice from "../voice.js";
import * as core from "./core.js";
import * as motes from "./motes.js";
import * as plate from "./plate.js";
import * as ring from "./ring.js";

export const kinds = { core, motes, person, plate, ring, voice };
export const parts = ["words", "round"];

/** So many jobs have a ring, from the core outwards. */
const RINGS = [41, 51, 61];
const VOTE = { r: 72, wide: 10 };
/** What is large if several jobs are there: one that has ended. */
const FIRST = { ended: 0, job: 1 };
/** @param {Record<string, any>} props @param {string} [id] @param {number} [z] */
const words = (props, id, z = 0) => ({ kind: "plate", part: "words", z, props, ...(id && { id }) });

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

/** @param {string} name What a voice calls the core. */
const table = (name) => from({
  vote(vote) {
    const arcs = shares(vote.answers, vote.state);
    return [
      { kind: "ring", part: "round", z: 1, id: "ring-vote", props: { ...VOTE, state: vote.state, arcs } },
      words({ ...news.vote(vote), rows: standing(vote).map((one) => ({ ...one, arc: arcs[one.at - 1] })) }),
    ];
  },
  job(job, id) {
    const ended = job.state === "done" || job.state === "failed", used = typeof job.used === "number" ? Math.min(1, Math.max(0, job.used)) : null;
    return [
      { kind: "ring", part: "round", z: 1, id: `ring-${id}`, props: { state: job.state, wide: 6, turns: !ended && used === null, arcs: [{ from: 0, part: job.state === "done" ? 1 : used ?? 0.2 }] } },
      words(news.job(job), `job-${id}`, ended ? FIRST.ended : FIRST.job),
    ];
  },
  work: (work) => (work.title ? [words({ ...news.work(work), core: true })] : []),
  question: ({ title, text, note }) => [words({ title, text, note, tone: "asks", core: true })],
  notice: (notice) => [words({ ...news.notice(notice), core: true })],
  card: (card) => [card.of === "person" ? { kind: "person", part: "round", z: card.nth, props: card } : words({ ...card, title: card.of === "cost" ? "" : card.title, core: card.of !== "line" })],
  caption: ({ by, text }) => (by === "persona" ? [{ kind: "voice", part: "round", id: "voice", props: { on: name, text } }] : []),
})();

/** @param {import("../news.js").Role} role */
export const orbit = (role) => only(role, () => {
  const name = `orbit-${role}`, look = table(name);
  /** The ring of each job. It keeps it until it goes. @type {Map<string, number>} */
  let slots = new Map();
  return (facts, now) => {
    const last = (/** @type {string} */ kind) => facts.findLast((fact) => fact.kind === kind);
    const { drawn, until } = look(fewer(facts, RINGS.length), now);
    const mine = drawn.filter(({ kind, id }) => kind === "ring" && id !== "ring-vote").map(({ id }) => id.slice(5));
    slots = new Map([...slots].filter(([id]) => mine.includes(id)));
    for (const id of mine) if (!slots.has(id)) slots.set(id, RINGS.findIndex((_, i) => ![...slots.values()].includes(i)));

    const first = drawn.find(({ kind }) => kind === "plate");
    for (const one of drawn) {
      if (one.kind === "plate") one.props = { ...one.props, small: role === "job" && one !== first, slot: slots.get(one.id.replace(/^job-/, "")) };
      if (one.kind === "ring" && one.id !== "ring-vote") one.props.r = RINGS[slots.get(one.id.slice(5)) ?? 0];
    }
    if (role === "cast") return { drawn, until };
    const raid = last("raid"), viewers = Number(raid?.props.viewers) || 0;
    if (role !== "crowd" && !viewers && !drawn.length) return { drawn: [], until };
    // What Claude cost is in the core, and the words beside it say the rest.
    const large = viewers ? `+${viewers}` : role === "cost" ? String(last("card")?.props.title ?? "") : "";
    const round = { part: "round", z: 0 }, circles = role === "crowd" || role === "raid";
    return { until, drawn: layered([
      ...(circles ? [{ ...round, id: "motes", kind: "motes", props: { messages: Number(last("crowd")?.props.messages ?? NaN), raid: viewers ? raid?.id : "", viewers } }] : []),
      { ...round, id: "core", kind: "core", props: { name, large, raid: viewers > 0, works: Boolean(last("work")) } },
      ...drawn.filter(({ kind }) => role !== "crowd" || kind !== "plate"),
    ]) };
  };
});
