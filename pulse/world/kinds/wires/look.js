// @ts-check
// A telephone line. What there is to tell hangs from it, and each message of chat is a bird that sits on it.
import { fewer, from, layered, news, standing } from "../../facts.js";
import { only } from "../news.js";
import * as voice from "../voice.js";
import * as bird from "./bird.js";
import * as frame from "./frame.js";
import * as hung from "./hung.js";
import * as line from "./line.js";

export const kinds = { bird, frame, hung, line, voice };
export const parts = ["sky", "board"];

/** More birds would hide the line, and more jobs have no room. */
const BIRDS = 8, RAIDERS = 16, SITS_MS = 45_000, MOST = 3;

/** @param {Record<string, any>} props @param {string} [id] */
const hangs = (props, id) => ({ kind: "hung", part: "board", props, ...(id && { id }) });

/** @param {string} on What the line is called. */
const table = (on) => from({
  raid: ({ viewers }, id) => (viewers ? [hangs({ on, title: `+${viewers}`, tone: "done", large: true }), ...Array.from({ length: Math.min(RAIDERS, viewers) }, (_, turn) => (
    { id: `flock-${turn}`, kind: "bird", part: "sky", props: { on, message: id, turn } }))] : []),
  vote(vote) {
    const rows = standing(vote), most = Math.max(1, ...rows.map(({ count }) => count));
    // The more there are for it, the lower it hangs.
    return [hangs({ on, of: "vote", ...news.vote(vote) }), ...rows.map(({ call, text, count, at }) => (
      { ...hangs({ on, of: "answer", title: call, text, note: count, tone: vote.state, low: count / most }, `vote-${at}`), z: at }))];
  },
  job: (job, id) => [hangs({ on, ...news.job(job) }, `job-${id}`)],
  work: (work) => (work.title ? [hangs({ on, of: "work", ...news.work(work) })] : []),
  usage: ({ cost, tokens }) => (cost || tokens ? [hangs({ on, of: "usage", title: cost || tokens, text: cost ? tokens : "" })] : []),
  question: ({ title, text, note }) => [hangs({ on, title, text, note, tone: "asks" })],
  notice: (notice) => [hangs({ on, ...news.notice(notice) })],
  card: (card) => (card.of === "person" ? [{ kind: "frame", part: "board", z: card.nth, props: { on, ...card } }] : card.of === "line" ? [] : [hangs({ on, ...card })]),
  caption: ({ by, text }) => (by === "persona" ? [{ kind: "voice", part: "sky", props: { on, text } }] : []),
})();

/** The birds of a crowd. It is told only how many messages there were, so a new one stands for whatever came since the last look. */
export function flock() {
  const birds = Array.from({ length: BIRDS }, (_, i) => ({ id: `bird-${i}`, until: 0, message: 0 }));
  let heard = NaN;
  return {
    /** One comes to a free place. If there is none, the one that has sat longest hops and stays. A page that was opened later does
     * not know who sat there. @param {number} messages @param {number} now */
    hear(messages, now) {
      if (messages > heard) {
        const bird = birds.reduce((first, other) => (other.until < first.until ? other : first));
        Object.assign(bird, { until: now + SITS_MS, message: messages });
      }
      heard = messages;
    },
    there: (/** @type {number} */ now) => birds.filter((bird) => now < bird.until),
  };
}

/** @param {import("../news.js").Role} role */
export const wires = (role) => only(role, () => {
  const name = `wires-${role}`, look = table(name), birds = flock();
  return (facts, now) => {
    const { drawn } = look(fewer(facts, MOST), now), lines = facts.filter(({ kind }) => kind === "card");
    // All of chat is on one sign, because a line each would need a longer cord.
    if (role === "chat" && lines.length) {
      const rows = lines.map(({ props }) => ({ call: props.title, text: props.text, color: props.color, count: "", won: false }));
      drawn.push({ id: "chat", ...hangs({ on: name, of: "chat", rows }), live: true, z: 0 });
    }
    birds.hear(Number(facts.findLast(({ kind }) => kind === "crowd")?.props.messages ?? NaN), now);
    const sit = birds.there(now), works = role === "crowd" && facts.some(({ kind }) => kind === "work");
    const told = drawn.filter(({ kind, props }) => role !== "crowd" || kind !== "hung" || props.of === "usage");
    if (role !== "crowd" && !told.length) return { drawn: [], until: Infinity };
    for (const { kind, props } of told) if (kind === "hung" && props.of === "usage") props.tone = works ? "working" : "";
    return { until: Math.min(Infinity, ...sit.map((one) => one.until)), drawn: layered([{ id: "line", kind: "line", part: "sky", z: -1, props: { name, works } },
      ...sit.map(({ id, message }) => ({ id, kind: "bird", part: "sky", z: 1, live: true, props: { on: name, message } })), ...told]) };
  };
});
