// What a persona says, and what you say. Your words stay above her answer. The name is there only if it could be another's.
import { from, nth } from "../../facts.js";
import * as text from "../../kinds/text.js";

export const kinds = { text };
export default from({
  caption: ({ by, text, tone, past, who }) => [{
    kind: "text",
    z: by === "host" ? (past ? -2 : -1) : 0,
    props: { by, text, tone, name: who?.cast?.length > 1 ? who.name : undefined, nth: nth(who) },
  }],
});
