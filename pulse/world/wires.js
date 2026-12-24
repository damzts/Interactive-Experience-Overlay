// @ts-check
// The telephone wires: as which kinds, and in which area, each fact of the stage is shown. The page knows no kind and no fact, and
// the hub knows nothing of this file.
import { report } from "./kit.js";

/** @typedef {import("./reduce.js").Fact} Fact */
/** What world.js draws. The higher `z` is on top in its area, or later in a column.
 * @typedef {{ id: string, kind: string, area: string, props: Record<string, any>, z: number, live?: boolean }} Drawn */

/** More birds would hide the line, and more raiders would say nothing more. */
const BIRDS = 12, RAIDERS = 24, SITS_MS = 45_000;

/** What a fact is drawn as. What is left out is that of the fact, and `z` is 0.
 * @type {Record<string, (props: any, id: string) => (Partial<Drawn> & { kind: string, area: string })[]>} */
export const FACTS = {
  message: ({ name, text, color, about }) => [{ kind: "text", area: "chat", props: { text: `${name}: ${text}`, color, about } }],
  // There is a crowd wherever there is a world, so the scenery comes with it. Its birds are below.
  crowd: () => ["line", "pole"].map((kind) => ({ id: kind, kind, area: "sky" })),
  raid: ({ viewers }, id) => Array.from({ length: Math.min(RAIDERS, viewers) }, (_, turn) => (
    { id: `raid-${turn}`, kind: "bird", area: "sky", z: 1, props: { on: "line", message: id, turn } })),
  vote({ question, text, note, state, answers }) {
    const sign = { kind: "sign", area: "board" }, of = answers.length;
    const signs = answers.map((/** @type {any} */ answer, /** @type {number} */ i) => ({
      ...sign, id: perch(i), props: { on: "line", title: answer.call, text: answer.text, count: answer.count, at: i + 1, of, tone: state },
    }));
    // The winner stays up beside the result, and the other answers go.
    const stay = signs.filter((/** @type {any} */ _, /** @type {number} */ i) => state === "open" || answers[i].won);
    return [{ ...sign, props: { on: "line", title: question, text, note, of, tone: state } }, ...stay];
  },
  job: ({ who, what, note, state, used, read_seconds }) => [{
    kind: state === "working" ? "tag" : "card", area: "board",
    props: { on: "pole", title: who, text: what, note, used, tone: state === "starting" ? "working" : state, scroll_seconds: read_seconds },
  }],
  work: ({ work, title, text, note }) => [
    { id: `lamp-${work}`, kind: "lamp", area: "sky", z: 1, props: { on: "lamp" } },
    ...(title ? [{ id: `thinking-${work}`, kind: "card", area: "board", z: 1, props: { title, text, note, tone: "working" } }] : []),
  ],
  usage: (props) => [{ kind: "meter", area: "board", z: 2, props: { ...props, on: "dial", tone: "done" } }],
  question: () => [{ kind: "window", area: "desk" }],
  // Whoever talks is in front of whoever looks in.
  speaker: (props) => [{ kind: "avatar", area: "persona", z: props.talking ? 1 : 0, props: { ...props, thinking: !props.talking } }],
  // The host's words stay above her answer.
  caption: ({ by, past }) => [{ kind: by === "host" ? "text" : "caption", area: "caption", z: by === "host" ? (past ? -2 : -1) : 0 }],
  // Last on the board, so that it moves nothing when it comes and goes.
  notice: ({ title, text, soon }) => [{ kind: "card", area: "board", z: 3, props: { title, text, tone: soon ? "asks" : "working" } }],
  // Behind the line.
  effect: () => [{ kind: "effect", area: "sky", z: -1 }],
  theme: () => [{ kind: "theme", area: "page" }],
};

/** A program outside the hub may say anything, and that must not stop the rest. @param {Fact} fact */
function shows({ id, kind, props }) {
  try {
    if (Object.hasOwn(FACTS, kind)) return FACTS[kind](props, id);
    report(`nothing shows a prop of kind ${kind}`);
  } catch (e) {
    report(`cannot show ${kind} ${id}: ${e}`);
  }
  return [];
}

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

/** Gives a way to turn the facts into what is drawn, bottom to top, and the time at which that changes by itself. */
export function wires() {
  const birds = flock();
  /** @param {Fact[]} facts In the order in which they came. @param {number} now In milliseconds. */
  return (facts, now) => {
    const last = (/** @type {string} */ kind) => facts.findLast((fact) => fact.kind === kind);
    const [crowd, raid] = [last("crowd"), last("raid")];
    birds.hear(crowd ? Number(crowd.props.messages) : NaN, now);
    const answers = last("vote")?.props.answers;
    birds.vote(Array.isArray(answers) ? answers : [], now);
    const sit = crowd ? birds.there(now) : [];
    /** @type {Drawn[]} */
    const drawn = sit.map(({ id, message, on }) => ({ id, kind: "bird", area: "sky", z: 1, live: true, props: { on, message } }));
    for (const fact of facts) {
      const { id, kind, props, live } = fact;
      // The birds of an earlier raid hop for the next one.
      if (kind === "raid" && fact !== raid) continue;
      for (const one of shows(fact)) drawn.push({ id, props, live, z: 0, ...one });
    }
    return { drawn: drawn.sort((a, b) => a.z - b.z), until: Math.min(...sit.map((bird) => bird.until)) };
  };
}
