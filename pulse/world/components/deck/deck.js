// @ts-check
// A hand of cards for all that the wires tell. What matters most stands large at the right of the hand, and of the others the left
// edge with the title is seen. Beside it is a pile, which grows with each message.
import { fewer, from, layered, news, standing } from "../../facts.js";
import * as voice from "../../kinds/voice.js";
import * as answer from "./answer.js";
import * as burst from "./burst.js";
import * as held from "./held.js";
import * as pile from "./pile.js";
import * as table from "./table.js";

export const kinds = { answer, burst, held, pile, table, voice };

/** So many jobs have room. */
const MOST = 4;
/** What is large if several things are there. The least comes first. */
const FIRST = { says: 0, question: 1, vote: 2, raid: 3, ended: 4, thinks: 5, soon: 6, job: 7, work: 8, notice: 9 };
/** How long a message stays on the pile, and how many are on it at most. */
export const LIES_MS = 45_000, HIGH = 14;

/** Lengths are in hundredths of the canvas height, and deck.css makes them fit a box of any shape. The hand is between these two. */
const LEFT = 18, RIGHT = 126;
/** How wide a large card is, one that has its answers beside it, one of those, and the space after it. */
const LARGE = 32, ASKS = 26, ANSWER = 13, APART = 0.8;
/** So much is seen of a card behind others, and all answers together are no wider than that. */
const PEEK = 10.5, ANSWERS = 60;

/** @param {keyof typeof FIRST} what @param {Record<string, any>} props @param {string} [id] */
const holds = (what, props, id) => ({ kind: "held", z: -FIRST[what], props: { of: what, ...props }, ...(id && { id }) });

/** A picture that the hub serves. @param {unknown} src */
const served = (src) => (typeof src === "string" && src.startsWith("/media/") ? src : "");

/** A persona has one card. It shows her picture, and what she says goes on it. @param {import("../../facts.js").Drawn[]} drawn */
function meet(drawn) {
  const says = drawn.find(({ props }) => props.of === "says"), her = drawn.find((one) => one !== says && one.id === says?.id);
  if (says) says.props.src = her?.props.src ?? "";
  return drawn.filter((one) => one !== her);
}

const look = from({
  raid: ({ viewers }, id) => (viewers ? [holds("raid", { title: `+${viewers}`, tone: "done", mark: "»" }),
    { kind: "burst", id: `burst-${id}`, z: 30, props: { cards: Math.min(burst.MOST, viewers) } }] : []),
  vote: (vote) => [holds("vote", { ...news.vote(vote), mark: "?", rows: standing(vote) })],
  job: (job, id) => [holds(job.state === "done" || job.state === "failed" ? "ended" : "job", news.job(job), `job-${id}`)],
  work: (work) => (work.title ? [holds("work", news.work(work))] : []),
  question: ({ title, text, note }) => [holds("question", { title, text, note, tone: "asks", mark: "?" })],
  notice: (notice) => [holds(notice.soon ? "soon" : "notice", { ...news.notice(notice), mark: "!" })],
  caption: ({ by, text, who, tone }) => (by === "persona" ? [
    holds("says", { title: who?.name ?? "", text, who, tone: "says", thought: tone === "thought", mark: "“" }, `who-${who?.id}`),
    { kind: "voice", props: { on: "hand", text } }] : []),
  speaker: ({ who, src }) => (served(src) ? [holds("thinks", { title: who?.name ?? "", src: served(src), tone: "says", mark: "…" }, `who-${who?.id}`)] : []),
})();

/** Where each card is. The last one is large. @param {import("../../facts.js").Drawn[]} hand @returns {import("../../facts.js").Drawn[]} */
export function deal(hand) {
  const first = hand.at(-1);
  if (!first) return [];
  const rows = first.props.of === "vote" ? first.props.rows : [];
  const wide = rows.length ? ASKS : LARGE, each = Math.min(ANSWER + APART, ANSWERS / (rows.length || 1));
  const others = hand.length - 1, room = RIGHT - LEFT - wide - each * rows.length;
  const peek = Math.min(PEEK, room / (others || 1));
  const start = LEFT + (room - peek * others) / 2, x = start + peek * others;
  hand.forEach((one, i) => {
    // The further from the large one, the more it leans and the lower it is.
    const far = others - i;
    one.props = { ...one.props, large: !far, x: start + peek * i, wide: far ? 0 : wide, peek, turn: far ? -1 - 0.9 * far : 0, down: far ? 1 + 0.12 * far ** 2 : 0, nth: i };
  });
  const answers = rows.map((/** @type {any} */ row, /** @type {number} */ i) => (
    { id: `answer-${row.at}`, kind: "answer", z: 10 + i, props: { ...row, high: row.count / Math.max(1, ...rows.map((/** @type {any} */ one) => one.count)), x: x + wide + APART + each * i, wide: each - APART, nth: hand.length + i } }));
  return [...hand, ...answers];
}

/** @returns {import("../../facts.js").Look} */
export default () => {
  let heard = NaN;
  /** When each message on the pile goes. @type {number[]} */
  let lies = [];
  return (facts, now) => {
    const messages = Number(facts.findLast(({ kind }) => kind === "crowd")?.props.messages ?? NaN);
    if (messages > heard) lies.push(...Array(Math.min(HIGH, messages - heard)).fill(now + LIES_MS));
    heard = messages;
    lies = lies.filter((until) => until > now).slice(-HIGH);
    const drawn = meet(look(fewer(facts, MOST), now).drawn);
    const usage = facts.findLast(({ kind }) => kind === "usage")?.props;
    const heap = facts.some(({ kind }) => kind === "crowd" || kind === "usage" || kind === "work") ? [{ id: "pile", kind: "pile", z: -20, props: { cards: lies.length, text: usage?.cost || usage?.tokens, works: facts.some(({ kind }) => kind === "work") } }] : [];
    const hand = deal(drawn.filter(({ kind }) => kind === "held"));
    const rest = drawn.filter(({ kind }) => kind !== "held");
    return { drawn: layered([{ id: "table", kind: "table", z: -30, props: {} }, ...heap, ...hand, ...rest]), until: lies[0] ?? Infinity };
  };
};
