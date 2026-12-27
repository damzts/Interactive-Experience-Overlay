// @ts-check
// A card for each persona, so that viewers see whom they can call. Several may think at once, and one of them talks.
import { layered, lookOf } from "../../facts.js";
import * as voice from "../../kinds/voice.js";
import { served } from "../../sets/deck/hand.js";
import * as person from "../../sets/deck/person.js";
import * as table from "../../sets/deck/table.js";

export const kinds = { person, table, voice };

const ON = "deck-cast";

/** @returns {import("../../facts.js").Look} */
export default () => (facts) => {
  const known = facts.findLast(({ kind }) => kind === "cast")?.props.personas;
  const active = facts.filter(({ kind }) => kind === "speaker").map(({ props }) => props);
  /** @type {{ id: string, name: string, src?: string | null }[]} */
  const all = Array.isArray(known) ? [...known] : [];
  // Whoever is on screen has a card, also if nobody said that it is there.
  for (const { who, src } of active) if (!all.some(({ id }) => id === who?.id)) all.push({ id: who?.id, name: who?.name ?? "", src });
  const of = (/** @type {string} */ id) => active.find(({ who }) => who?.id === id);
  const talks = all.findIndex(({ id }) => of(id)?.talking);
  const cards = all.map(({ id, name, src }, nth) => {
    const now = of(id), does = now ? (now.talking ? "talks" : "thinks") : "waits";
    // A voice shakes the second place of a table the most.
    const place = 1 + Math.abs(nth - Math.max(0, talks));
    return { id: `who-${id}`, kind: "person", z: nth, props: { name, src: served(now?.src) || served(src), does, color: lookOf({ id }).color, nth, of: all.length, place } };
  });
  const says = facts.findLast(({ kind, props }) => kind === "caption" && props.by === "persona")?.props;
  const heard = says ? [{ id: "voice", kind: "voice", z: 0, props: { on: ON, text: says.text } }] : [];
  return { drawn: layered([{ id: "table", kind: "table", z: -1, props: { name: ON } }, ...cards, ...heard]), until: Infinity };
};
