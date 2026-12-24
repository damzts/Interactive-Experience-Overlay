// What a persona says, and what you say. Your words stay above her answer.
import { from } from "../../facts.js";
import * as text from "../../kinds/text.js";

export const kinds = { text };
export default from({
  caption: ({ by, past }) => [{ kind: "text", z: by === "host" ? (past ? -2 : -1) : 0 }],
});
