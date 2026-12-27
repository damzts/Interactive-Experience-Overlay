// @ts-check
// What a component that tells one kind of news takes from the stage. Every look asks this file, so all of them tell the same.
// Those facts that have no words of their own for a card become one here, of the kind `card`.
import { lookOf } from "../facts.js";

/** @typedef {import("../facts.js").Fact} Fact */
/** The kinds of facts for each, as in its component.toml. */
export const SHOWS = {
  cast: ["cast", "speaker", "caption"], chat: ["message"], says: ["caption"], vote: ["vote"], job: ["job"], work: ["work"],
  question: ["question"], hint: ["notice"], raid: ["raid"], now: ["now"], cost: ["usage"], crowd: ["crowd", "work"],
};
/** @typedef {keyof typeof SHOWS} Role */

/** So many lines of chat have room. */
const LINES = 4, MINUTE = 60_000;

/** A picture that the hub serves. @param {unknown} src */
export const served = (src) => (typeof src === "string" && src.startsWith("/media/") ? src : "");

/** Every persona that can be called, and what it does now. Several may think at once, and one of them talks.
 * @param {Fact[]} facts @returns {{ id: string, name: string, src: string, does: "waits" | "thinks" | "talks", color?: string | null }[]} */
export function people(facts) {
  const known = facts.findLast(({ kind }) => kind === "cast")?.props.personas;
  const active = facts.filter(({ kind }) => kind === "speaker").map(({ props }) => props);
  /** @type {{ id: string, name: string, src?: string | null }[]} */
  const all = Array.isArray(known) ? [...known] : [];
  // Whoever is on screen is there, also if nobody said so.
  for (const { who, src } of active) if (!all.some(({ id }) => id === who?.id)) all.push({ id: who?.id, name: who?.name ?? "", src });
  return all.map(({ id, name, src }) => {
    const now = active.find(({ who }) => who?.id === id);
    return { id, name, src: served(now?.src) || served(src), does: now ? (now.talking ? "talks" : "thinks") : "waits", color: lookOf({ id }).color };
  });
}

/** In words that are the same in English and Spanish. Nothing in the first minute. @param {number} ms */
export function lasted(ms) {
  const all = Math.floor(ms / MINUTE), [hours, minutes] = [Math.floor(all / 60), all % 60];
  return all > 0 ? [hours && `${hours} h`, minutes && `${minutes} min`].filter(Boolean).join(" ") : "";
}

/** @param {string} id @param {Record<string, any>} props @param {boolean} [live] @returns {Fact} */
const card = (id, props, live) => /** @type {Fact} */ ({ id, kind: "card", props, live });
const persona = (/** @type {Fact} */ { kind, props }) => kind === "caption" && props.by === "persona";

/** `of` says which. @type {Partial<Record<Role, (facts: Fact[]) => Fact[]>>} */
const CARDS = {
  cast: (facts) => people(facts).map((one, nth, all) => card(`who-${one.id}`, { of: "person", ...one, title: one.name, nth, all: all.length })),
  chat: (facts) => facts.slice(-LINES).map(({ id, props, live }) => card(id, { of: "line", title: props.name, text: props.text, color: props.color }, live)),
  says: (facts) => facts.filter(persona).map(({ id, props, live }) => (
    card(`says-${id}`, { of: "says", title: props.who?.name ?? "", text: props.text, thought: props.tone === "thought" }, live))),
  now: (facts) => facts.filter(({ props }) => props.text).slice(-1).map(({ id, props, live }) => (
    card(id, { of: "now", title: props.text, text: Number.isFinite(props.since) ? lasted(Date.now() - props.since) : "" }, live))),
  // What cost nothing is told by its tokens.
  cost: (facts) => facts.filter(({ props }) => props.cost || props.tokens).slice(-1).map(({ id, props, live }) => (
    card(id, { of: "cost", large: true, title: props.cost || props.tokens, text: props.calls, note: props.last, count: props.count }, live))),
};

/** The look of a component that tells only this. @param {Role} role @param {() => import("../facts.js").Look} make @returns {() => import("../facts.js").Look} */
export const only = (role, make) => () => {
  const look = make();
  return (all, now) => {
    const facts = all.filter(({ kind }) => SHOWS[role].includes(kind));
    const { drawn, until } = look([...facts, ...(CARDS[role]?.(facts) ?? [])], now);
    // The minutes since something began.
    return { drawn, until: role === "now" && facts.length ? Math.min(until, now + MINUTE - (Date.now() % MINUTE)) : until };
  };
};
