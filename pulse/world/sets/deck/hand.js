// @ts-check
// A hand of cards. What matters most stands large at the right of the hand, and of the others the left edge with the title is seen.
// The deck holds all news in one hand, and the rest of its set one kind of news each.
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

/** How wide a large card is, one that has its answers beside it, one of those, and the space after it. Lengths are in --c of deck.css. */
const LARGE = 32, ASKS = 26, ANSWER = 13, APART = 0.8;
/** So much is seen of a card behind others, and all answers together are no wider than that. */
const PEEK = 10.5, ANSWERS = 60;

/** @param {keyof typeof FIRST} what @param {Record<string, any>} props @param {string} [id] */
const holds = (what, props, id) => ({ kind: "held", z: -FIRST[what], props: { of: what, ...props }, ...(id && { id }) });

/** A picture that the hub serves. @param {unknown} src */
export const served = (src) => (typeof src === "string" && src.startsWith("/media/") ? src : "");

/** A persona has one card. It shows her picture, and what she says goes on it. @param {import("../../facts.js").Drawn[]} drawn */
function meet(drawn) {
  const says = drawn.find(({ props }) => props.of === "says"), her = drawn.find((one) => one !== says && one.id === says?.id);
  if (says) says.props.src = her?.props.src ?? "";
  return drawn.filter((one) => one !== her);
}

/** @param {string} name Of the table that a voice shakes. */
const lookOn = (name) => from({
  raid: ({ viewers }, id) => (viewers ? [holds("raid", { title: `+${viewers}`, tone: "done", mark: "»" }),
    { kind: "burst", id: `burst-${id}`, z: 30, props: { cards: Math.min(burst.MOST, viewers) } }] : []),
  vote: (vote) => [holds("vote", { ...news.vote(vote), mark: "?", rows: standing(vote) })],
  job: (job, id) => [holds(job.state === "done" || job.state === "failed" ? "ended" : "job", news.job(job), `job-${id}`)],
  work: (work) => (work.title ? [holds("work", news.work(work))] : []),
  question: ({ title, text, note }) => [holds("question", { title, text, note, tone: "asks", mark: "?" })],
  notice: (notice) => [holds(notice.soon ? "soon" : "notice", { ...news.notice(notice), mark: "!" })],
  caption: ({ by, text, who, tone }) => (by === "persona" ? [
    holds("says", { title: who?.name ?? "", text, who, tone: "says", thought: tone === "thought", mark: "“" }, `who-${who?.id}`),
    { kind: "voice", props: { on: name, text } }] : []),
  speaker: ({ who, src }) => (served(src) ? [holds("thinks", { title: who?.name ?? "", src: served(src), tone: "says", mark: "…" }, `who-${who?.id}`)] : []),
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

/** The pile beside a hand, which grows with each message. */
function heap() {
  let heard = NaN;
  /** When each message on the pile goes. @type {number[]} */
  let lies = [];
  return (/** @type {import("../../facts.js").Fact[]} */ facts, /** @type {number} */ now) => {
    const messages = Number(facts.findLast(({ kind }) => kind === "crowd")?.props.messages ?? NaN);
    if (messages > heard) lies.push(...Array(Math.min(HIGH, messages - heard)).fill(now + LIES_MS));
    heard = messages;
    lies = lies.filter((until) => until > now).slice(-HIGH);
    const usage = facts.findLast(({ kind }) => kind === "usage")?.props, works = facts.some(({ kind }) => kind === "work");
    const there = works || facts.some(({ kind }) => kind === "crowd" || kind === "usage");
    return { drawn: there ? [{ id: "pile", kind: "pile", z: -20, props: { cards: lies.length, text: usage?.cost || usage?.tokens, works } }] : [], until: lies[0] ?? Infinity };
  };
}

/** The look of a component of the set. `shows` is as in its component.toml, and `across` as in its stylesheet. With `piled` there is a
 * pile at the left, and without cards only that.
 * @param {{ name: string, shows: string[], across: number, piled?: boolean, cards?: boolean }} how @returns {() => import("../../facts.js").Look} */
export const hand = ({ name, shows, across, piled = false, cards = true }) => () => {
  const pile = piled ? heap() : null, look = lookOn(name);
  return (all, now) => {
    const facts = all.filter(({ kind }) => shows.includes(kind));
    const beside = pile?.(facts, now), drawn = cards ? meet(look(fewer(facts, MOST), now).drawn) : [];
    const dealt = deal(drawn.filter(({ kind }) => kind === "held"), piled ? 18 : 1, across - (piled ? 2 : 1));
    const rest = drawn.filter(({ kind }) => kind !== "held");
    return { drawn: layered([{ id: "table", kind: "table", z: -30, props: { name } }, ...(beside?.drawn ?? []), ...dealt, ...rest]), until: beside?.until ?? Infinity };
  };
};
