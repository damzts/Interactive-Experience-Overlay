// @ts-check
// What Claude thinks about. A new thought comes in front, and those before it go back, smaller and dimmer. If nothing may be told of the
// work, there is one without words, and what was told before is forgotten.
import { show } from "../../facts.js";
import * as thought from "./thought.js";

export const kinds = { thought };

/** So many are seen. */
const MOST = 3;

/** @type {import("../../facts.js").Table} */
const FACTS = { work: ({ title, text }) => [{ kind: "thought", props: { text: String(text || title || "") } }] };

/** @returns {import("../../facts.js").Look} */
export default () => {
  /** What each work has thought, the newest first. `at` counts them over all works. @type {Map<string, { at: number, text: string, live: boolean }[]>} */
  let past = new Map();
  let count = 0;
  return (facts) => {
    past = new Map(facts.flatMap((fact) => show(FACTS, fact)).map(({ id, live, props: { text } }) => {
      const before = past.get(id) ?? [];
      if (before[0]?.text === text) return [id, before];
      const next = { at: count++, text, live: Boolean(live) || before.length > 0 };
      return [id, text ? [next, ...before.filter((one) => one.text)].slice(0, MOST) : [next]];
    }));
    // What is thought now goes before all that was, also with two works at once.
    const all = [...past].flatMap(([id, thoughts]) => thoughts.map((one, age) => ({ id: `${id}/${one.at}`, now: age === 0, ...one })))
      .sort((a, b) => Number(b.now) - Number(a.now) || b.at - a.at).slice(0, MOST);
    const drawn = all.map(({ id, live, text }, back) => ({ id, kind: "thought", live, z: -back, props: { text, back } }));
    return { drawn: drawn.reverse(), until: Infinity };
  };
};
