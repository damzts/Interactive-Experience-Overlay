// What a persona says, and what you say. Your words stay above her answer. The name is there only if it could be another's.
import { layered, lookOf, nth, show, stands } from "../../facts.js";
import * as text from "../../kinds/text.js";
import * as speech from "./speech.js";

export const kinds = { speech, text };

/** @returns {import("../../facts.js").Look} */
export default () => (facts, now) => {
  const at = stands(facts, now);
  /** @type {import("../../facts.js").Table} */
  const table = {
    caption: ({ by, text, tone, past, who }) => (by === "host"
      ? [{ kind: "text", z: past ? -2 : -1, props: { by, text } }]
      : [{ kind: "speech", props: { text, tone, name: who?.cast?.length > 1 ? who.name : undefined, nth: nth(who), look: lookOf(who), side: at.get(who?.id) } }]),
  };
  return { drawn: layered(facts.flatMap((fact) => show(table, fact))), until: Infinity };
};
