// What stays of the evening, as a street that fills up, and a light in one of its houses while a persona talks or thinks.
import { from } from "../../facts.js";
import * as home from "./home.js";
import * as skyline from "./skyline.js";

export const kinds = { skyline, home };

const look = from({
  evening: () => [{ kind: "skyline" }],
  // One light, however many there are.
  speaker: () => [{ kind: "home", id: "home", z: 1, props: {} }],
})();

/** @returns {import("../../facts.js").Look} */
export default () => (facts, now) => {
  const { drawn, until } = look(facts, now);
  return { drawn: drawn.filter(({ id }, i) => drawn.findIndex((other) => other.id === id) === i), until };
};
