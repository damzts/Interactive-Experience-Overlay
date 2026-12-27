// @ts-check
// A hand of cards. What matters most stands large at the right of the hand, and of the others the left edge with the title is seen.
import { fewer, from, layered, news, standing } from "../../facts.js";
import { only, people } from "../news.js";
import * as voice from "../voice.js";
import * as answer from "./answer.js";
import * as burst from "./burst.js";
import * as held from "./held.js";
import * as person from "./person.js";
import * as pile from "./pile.js";
import * as table from "./table.js";

export const kinds = { answer, burst, held, person, pile, table, voice };

/** So many jobs have room. */
const MOST = 4;
/** What is large if several jobs are there: one that has ended. */
const FIRST = { ended: 0, job: 1 };
/** How many --c its hand is across, as in the stylesheet of the component. */
const ACROSS = { cast: 0, chat: 66, says: 34, vote: 90, job: 66, work: 44, question: 34, hint: 34, raid: 66, now: 34, cost: 18, crowd: 18 };
/** How long a message stays on the pile, and how many are on it at most. */
export const LIES_MS = 45_000, HIGH = 14;

/** How wide a large card is, one that has its answers beside it, one of those, and the space after it. Lengths are in --c of deck.css. */
const LARGE = 32, ASKS = 26, ANSWER = 13, APART = 0.8;
/** So much is seen of a card behind others, and all answers together are no wider than that. */
const PEEK = 10.5, ANSWERS = 60;

/** @param {string} what @param {Record<string, any>} props @param {string} [id] */
const holds = (what, props, id) => ({ kind: "held", z: -(what === "job" ? FIRST.job : FIRST.ended), props: { of: what, ...props }, ...(id && { id }) });

/** What is in the corner of some. @type {Record<string, string>} */
const MARKS = { now: "♪" };

/** @param {string} name Of the table that a voice shakes. */
const lookOn = (name) => from({
  raid: ({ viewers }, id) => (viewers ? [holds("raid", { title: `+${viewers}`, tone: "done", mark: "»" }),
    { kind: "burst", id: `burst-${id}`, z: 30, props: { cards: Math.min(burst.MOST, viewers) } }] : []),
  vote: (vote) => [holds("vote", { ...news.vote(vote), mark: "?", rows: standing(vote) })],
  job: (job, id) => [holds(job.state === "done" || job.state === "failed" ? "ended" : "job", news.job(job), `job-${id}`)],
  work: (work) => (work.title ? [holds("work", news.work(work))] : []),
  question: ({ title, text, note }) => [holds("question", { title, text, note, tone: "asks", mark: "?" })],
  notice: (notice) => [holds("notice", { ...news.notice(notice), mark: "!" })],
  card: (card) => [holds(card.of, { ...card, tone: card.of, mark: MARKS[card.of] ?? "“" })],
  caption: ({ by, text }) => (by === "persona" ? [{ kind: "voice", props: { on: name, text } }] : []),
})();

/** Where each card is, between `left` and `right`. The last one is large. @param {import("../../facts.js").Drawn[]} hand
 * @param {number} left @param {number} right @returns {import("../../facts.js").Drawn[]} */
export function deal(hand, left, right) {
  const first = hand.at(-1);
  if (!first) return [];
  const rows = first.props.of === "vote" ? first.props.rows : [];
  const wide = rows.length ? ASKS : LARGE, each = Math.min(ANSWER + APART, ANSWERS / (rows.length || 1));
  const others = hand.length - 1, room = right - left - wide - each * rows.length;
  const peek = Math.min(PEEK, room / (others || 1));
  const start = left + (room - peek * others) / 2, x = start + peek * others;
  hand.forEach((one, i) => {
    // The further from the large one, the more it leans and the lower it is.
    const far = others - i;
    one.props = { ...one.props, large: !far, x: start + peek * i, wide: far ? 0 : wide, peek, turn: far ? -1 - 0.9 * far : 0, down: far ? 1 + 0.12 * far ** 2 : 0, nth: i };
  });
  const answers = rows.map((/** @type {any} */ row, /** @type {number} */ i) => (
    { id: `answer-${row.at}`, kind: "answer", z: 10 + i, props: { ...row, high: row.count / Math.max(1, ...rows.map((/** @type {any} */ one) => one.count)), x: x + wide + APART + each * i, wide: each - APART, nth: hand.length + i } }));
  return [...hand, ...answers];
}

/** The pile, which grows with each message. */
function heap() {
  let heard = NaN;
  /** When each message on the pile goes. @type {number[]} */
  let lies = [];
  return (/** @type {import("../../facts.js").Fact[]} */ facts, /** @type {number} */ now) => {
    const messages = Number(facts.findLast(({ kind }) => kind === "crowd")?.props.messages ?? NaN);
    if (messages > heard) lies.push(...Array(Math.min(HIGH, messages - heard)).fill(now + LIES_MS));
    heard = messages;
    lies = lies.filter((until) => until > now).slice(-HIGH);
    const works = facts.some(({ kind }) => kind === "work");
    const there = works || facts.some(({ kind }) => kind === "crowd");
    return { drawn: there ? [{ id: "pile", kind: "pile", z: -20, props: { cards: lies.length, works } }] : [], until: lies[0] ?? Infinity };
  };
}

/** The pile of what was used, with a card for each call and the sum on top. @type {import("../../facts.js").Look} */
const spent = (facts) => {
  const { title, text, count } = facts.findLast(({ kind }) => kind === "card")?.props ?? {}, calls = Math.max(1, Number(count) || 0);
  // One card is the pile without any on it.
  return { drawn: title ? [{ id: "pile", kind: "pile", z: 0, props: { cards: Math.min(HIGH, calls - 1), works: false, title, text, calls } }] : [], until: Infinity };
};

/** A card for each persona. @param {string} name @returns {import("../../facts.js").Look} */
const cast = (name) => (facts) => {
  const all = people(facts), talks = Math.max(0, all.findIndex(({ does }) => does === "talks"));
  // A voice shakes the second place of a table the most.
  const cards = all.map((one, nth) => ({ id: `who-${one.id}`, kind: "person", z: nth, props: { ...one, nth, of: all.length, place: 1 + Math.abs(nth - talks) } }));
  const says = facts.findLast(({ kind, props }) => kind === "caption" && props.by === "persona")?.props;
  const heard = says ? [{ id: "voice", kind: "voice", z: 0, props: { on: name, text: says.text } }] : [];
  return { drawn: layered([{ id: "table", kind: "table", z: -1, props: { name } }, ...cards, ...heard]), until: Infinity };
};

/** @param {import("../news.js").Role} role */
export const deck = (role) => only(role, () => {
  const name = `deck-${role}`, look = lookOn(name), across = ACROSS[role];
  if (role === "crowd") return heap();
  if (role === "cost") return spent;
  if (role === "cast") return cast(name);
  return (facts, now) => {
    const { drawn } = look(fewer(facts, MOST), now), dealt = deal(drawn.filter(({ kind }) => kind === "held"), 1, across - 1);
    return { drawn: layered([{ id: "table", kind: "table", z: -30, props: { name } }, ...dealt, ...drawn.filter(({ kind }) => kind !== "held")]), until: Infinity };
  };
});
