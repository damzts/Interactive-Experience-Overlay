// @ts-check
// What a component may use to turn facts into what is drawn.
import { report } from "./kit.js";

/** @typedef {import("./reduce.js").Fact} Fact */
/** What world.js draws, with the file in `kinds` of the component. The higher `z` is on top, or later in a column. `part` is one of
 * the `parts` of the component, if it has some.
 * @typedef {{ id: string, kind: string, part?: string, props: Record<string, any>, z: number, live?: boolean }} Drawn */
/** `until` is when that changes by itself, in milliseconds.
 * @typedef {(facts: Fact[], now: number) => { drawn: Drawn[], until: number }} Look */
/** What each kind of fact is drawn as. What is left out is that of the fact, and `z` is 0.
 * @typedef {Record<string, (props: any, id: string) => (Partial<Drawn> & { kind: string })[]>} Table */

/** Which colour a persona has: that of its place in the cast, so no two of the first four are alike, on every page and after a reload.
 * @param {{ id: string, cast?: string[] } | undefined} who */
export const nth = (who) => Math.max(0, who?.cast?.indexOf(who.id) ?? 0) % 4;

/** A fact that is not in the table is for others. A program outside the hub may say anything, and that must not stop the rest.
 * @param {Table} table @param {Fact} fact @returns {Drawn[]} */
export function show(table, { id, kind, props, live }) {
  if (!Object.hasOwn(table, kind)) return [];
  try {
    return table[kind](props, id).map((one) => ({ id, props, live, z: 0, ...one }));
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

/** The answers of a vote that are still up, each with its place from 1. The winner stays beside the result, and the others go.
 * @param {any} vote @returns {{ call: string, text: string, count: number, won: boolean, at: number }[]} */
export const standing = ({ state, answers }) => answers.map((/** @type {any} */ one, /** @type {number} */ i) => ({ ...one, at: i + 1 }))
  .filter((/** @type {any} */ one) => state === "open" || one.won);

/** Bottom to top. @param {Drawn[]} drawn */
export const layered = (drawn) => drawn.sort((a, b) => a.z - b.z);

/** The look of a component that needs nothing but the facts. @param {Table} table @returns {() => Look} */
export const from = (table) => () => (facts) => ({ drawn: layered(facts.flatMap((fact) => show(table, fact))), until: Infinity });
