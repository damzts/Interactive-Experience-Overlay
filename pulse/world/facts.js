// @ts-check
// What a component may use to turn facts into what is drawn.
import { report } from "./kit.js";

/** @typedef {import("./reduce.js").Fact} Fact */
/** What world.js draws, with the file in `kinds` of the component. The higher `z` is on top, or later in a column. `part` is one of
 * the `parts` of the component, if it has some.
 * @typedef {{ id: string, kind: string, part?: string, props: Record<string, any>, z: number, live?: boolean }} Drawn */
/** `until` is when that changes by itself, in milliseconds.
 * @typedef {(facts: Fact[], now: number) => { drawn: Drawn[], until: number }} Look */
/** What each kind of fact is drawn as. What is left out is that of the fact, and `z` is 0. `end` is when the fact goes, in milliseconds
 * of 1970, if it does so by itself.
 * @typedef {Record<string, (props: any, id: string, end?: number) => (Partial<Drawn> & { kind: string })[]>} Table */

/** Which colour a persona has: that of its place in the cast, so no two of the first four are alike, on every page and after a reload.
 * @param {{ id: string, cast?: string[] } | undefined} who */
export const nth = (who) => Math.max(0, who?.cast?.indexOf(who.id) ?? 0) % 4;

/** How a persona looks, as `[persona.<id>.look]` says.
 * @typedef {{ comes_from: string[], moves: string, color?: string | null, caption: string, words: string }} Dress */
/** @type {Record<string, Dress>} */
let looks = {};
/** @param {Record<string, Dress> | null | undefined} all By the id. */
export const dress = (all) => { looks = all ?? {}; };
/** @param {{ id: string } | undefined} who @returns {Dress} */
export const lookOf = (who) => ({ comes_from: [], moves: "bob", caption: "theme", words: "rise", ...(who && looks[who.id]) });

/** Whoever comes back sooner stands where it stood. Longer than the picture takes to go. */
const AWAY_MS = 2500;
/** Where each persona stands or stood, whose turn is next, and since when it is away. @type {Map<string, { side?: string, turn: number, away: number | null }>} */
const stood = new Map();
const corner = (/** @type {string | undefined} */ side) => side?.replace("bottom-", "");

/** Where each persona with a picture stands now, by its id. It is nothing for a place in world.toml. Every component gets the same answer.
 * @param {Fact[]} facts @param {number} now @returns {Map<string, string | undefined>} */
export function stands(facts, now) {
  const here = facts.flatMap(({ kind, props }) => (kind === "speaker" && props.src && props.who ? [/** @type {{ id: string }} */ (props.who)] : []));
  for (const [id, one] of stood) if (one.away === null && !here.some((who) => who.id === id)) one.away = now;
  for (const who of here) {
    const before = stood.get(who.id);
    if (before && (before.away === null || now - before.away < AWAY_MS)) {
      before.away = null;
      continue;
    }
    const from = lookOf(who).comes_from, first = before?.turn ?? 0;
    const taken = [...stood.values()].filter(({ away }) => away === null).map(({ side }) => corner(side));
    const turns = from.map((_, i) => (first + i) % from.length);
    const turn = turns.find((i) => !taken.includes(corner(from[i]))) ?? turns[0] ?? 0;
    stood.set(who.id, { side: from[turn], turn: turn + 1, away: null });
  }
  return new Map(here.map(({ id }) => [id, stood.get(id)?.side]));
}

/** A fact that is not in the table is for others. A program outside the hub may say anything, and that must not stop the rest.
 * @param {Table} table @param {Fact} fact @returns {Drawn[]} */
export function show(table, { id, kind, props, live, expires_at }) {
  if (!Object.hasOwn(table, kind)) return [];
  try {
    return table[kind](props, id, expires_at).map((one) => ({ id, props, live, z: 0, ...one }));
  } catch (e) {
    report(`cannot show ${kind} ${id}: ${e}`);
    return [];
  }
}

/** What a fact has to tell, in the words of a card, so that every component reads it the same way. @type {Record<string, (props: any) => Record<string, any>>} */
export const news = {
  job: ({ who, what, note, state, used, read_seconds }) => (
    { title: who, text: what, note, used, tone: state === "starting" ? "working" : state, scroll_seconds: read_seconds }),
  notice: ({ title, text, soon }) => ({ title, text, tone: soon ? "asks" : "working" }),
  vote: ({ question, text, note, state }) => ({ title: question, text, note, tone: state }),
  work: ({ title, text, note }) => ({ title, text, note, tone: "working" }),
};

/** There is no room for any number of jobs. With more than `most` these are what ended and what began last, and how many others there are.
 * @param {Fact[]} facts @param {number} most @returns {Fact[]} */
export function fewer(facts, most) {
  const jobs = facts.filter(({ kind }) => kind === "job");
  if (jobs.length <= most) return facts;
  const ended = (/** @type {Fact} */ { props }) => Number(props.state === "done" || props.state === "failed");
  const first = new Set(jobs.reverse().sort((a, b) => ended(b) - ended(a)).slice(0, most - 1));
  const rest = { who: `+${jobs.length - first.size}`, what: "", note: "", state: "working" };
  return [...facts.filter((fact) => fact.kind !== "job" || first.has(fact)), { ...jobs[0], id: "more", props: rest }];
}

/** The answers of a vote that are still up, each with its place from 1. The winner stays beside the result, and the others go.
 * @param {any} vote @returns {{ call: string, text: string, count: number, won: boolean, at: number }[]} */
export const standing = ({ state, answers }) => answers.map((/** @type {any} */ one, /** @type {number} */ i) => ({ ...one, at: i + 1 }))
  .filter((/** @type {any} */ one) => state === "open" || one.won);

/** Bottom to top. @param {Drawn[]} drawn */
export const layered = (drawn) => drawn.sort((a, b) => a.z - b.z);

/** The look of a component that needs nothing but the facts. @param {Table} table @returns {() => Look} */
export const from = (table) => () => (facts) => ({ drawn: layered(facts.flatMap((fact) => show(table, fact))), until: Infinity });
