// @ts-check
// The telephone wires: a bird for each message, and all that hangs from the line or is on the pole. The page tells it the facts, and
// the hub knows nothing of this file.
import { layered, news, show, standing } from "../../facts.js";
import * as bird from "./bird.js";
import * as card from "./card.js";
import * as lamp from "./lamp.js";
import * as line from "./line.js";
import * as meter from "./meter.js";
import * as pole from "./pole.js";
import * as sign from "./sign.js";
import * as tag from "./tag.js";
import * as voice from "../../kinds/voice.js";
import * as window from "./window.js";

export const kinds = { bird, card, lamp, line, meter, pole, sign, tag, voice, window };
/** Back to front. What hangs is in the order of its part. */
export const parts = ["sky", "board", "desk"];

/** More birds would hide the line, and more raiders would say nothing more. */
const BIRDS = 12, RAIDERS = 24, SITS_MS = 45_000;

/** The birds of a crowd are below. @type {import("../../facts.js").Table} */
const FACTS = {
  raid: ({ viewers }, id) => Array.from({ length: Math.min(RAIDERS, viewers) }, (_, turn) => (
    { id: `raid-${turn}`, kind: "bird", part: "sky", z: 1, props: { on: "line", message: id, turn } })),
  vote(vote) {
    const one = { kind: "sign", part: "board" }, of = vote.answers.length;
    return [
      { ...one, props: { on: "line", of, ...news.vote(vote) } },
      ...standing(vote).map(({ call, text, count, at }) => ({ ...one, id: perch(at - 1), props: { on: "line", title: call, text, count, at, of, tone: vote.state } })),
    ];
  },
  // The styles know a job by its id, because a thought and a hint are cards too.
  job: (job, id) => [{ id: `job-${id}`, kind: job.state === "working" ? "tag" : "card", part: "board", props: { on: "pole", ...news.job(job) } }],
  work: (work) => [
    { id: `lamp-${work.work}`, kind: "lamp", part: "sky", z: 1, props: { on: "lamp" } },
    ...(work.title ? [{ id: `thinking-${work.work}`, kind: "card", part: "board", z: 1, props: news.work(work) }] : []),
  ],
  usage: (props) => [{ kind: "meter", part: "board", z: 2, props: { ...props, on: "dial", tone: "done" } }],
  question: () => [{ kind: "window", part: "desk" }],
  caption: ({ by, text }) => (by === "persona" ? [{ kind: "voice", part: "sky", props: { on: "line", text } }] : []),
  // Last on the board, so that it moves nothing when it comes and goes.
  notice: (notice) => [{ kind: "card", part: "board", z: 3, props: news.notice(notice) }],
};

/** The sign of an answer, counted from 0, which is also a place. @param {number} answer */
const perch = (answer) => `vote-${answer + 1}`;

/** The birds of a crowd. It is told only how many messages there were, so a new one stands for whatever came since the last look. */
export function flock() {
  const birds = Array.from({ length: BIRDS }, (_, i) => ({ id: `bird-${i}`, until: 0, message: 0, on: "line" }));
  let heard = NaN;
  /** @type {number[]} */
  let counts = [];
  const there = (/** @type {number} */ now) => birds.filter((bird) => now < bird.until);
  return {
    /** One comes to a free place. If there is none, the one that has sat longest hops and stays. A page that was opened later does
     * not know who sat there. @param {number} messages @param {number} now */
    hear(messages, now) {
      if (messages > heard) {
        const bird = birds.reduce((first, other) => (other.until < first.until ? other : first));
        Object.assign(bird, { until: now + SITS_MS, message: messages, on: "line" });
      }
      heard = messages;
    },
    /** For each new vote the bird that came last goes to the sign. Without answers there is no vote.
     * @param {{ count: number }[]} answers @param {number} now */
    vote(answers, now) {
      if (!answers.length) for (const bird of birds) bird.on = "line";
      answers.forEach(({ count }, i) => {
        const free = there(now).filter((bird) => bird.on === "line").sort((a, b) => b.message - a.message);
        for (const bird of free.slice(0, Math.max(0, count - (counts[i] ?? count)))) bird.on = perch(i);
      });
      counts = answers.map(({ count }) => count);
    },
    there,
  };
}

/** @returns {import("../../facts.js").Look} */
export default function wires() {
  const birds = flock();
  return (facts, now) => {
    const last = (/** @type {string} */ kind) => facts.findLast((fact) => fact.kind === kind);
    const raid = last("raid"), answers = last("vote")?.props.answers;
    birds.hear(Number(last("crowd")?.props.messages ?? NaN), now);
    birds.vote(Array.isArray(answers) ? answers : [], now);
    const sit = birds.there(now);
    /** @type {import("../../facts.js").Drawn[]} */
    const scenery = ["line", "pole"].map((kind) => ({ id: kind, kind, part: "sky", props: {}, z: -1 }));
    /** @type {import("../../facts.js").Drawn[]} */
    const sat = sit.map(({ id, message, on }) => ({ id, kind: "bird", part: "sky", z: 1, live: true, props: { on, message } }));
    // The birds of an earlier raid hop for the next one.
    const current = facts.filter((fact) => fact.kind !== "raid" || fact === raid);
    const drawn = layered([...scenery, ...sat, ...current.flatMap((fact) => show(FACTS, fact))]);
    return { drawn, until: Math.min(...sit.map((bird) => bird.until)) };
  };
}
