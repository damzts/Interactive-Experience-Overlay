// The lines of chat, the newest at the bottom.
import { from } from "../../facts.js";
import * as text from "../../kinds/text.js";

export const kinds = { text };
export default from({
  message: ({ name, text, color, about }) => [{ kind: "text", props: { name: `${name}:`, text, color, about } }],
});
