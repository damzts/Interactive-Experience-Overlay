// @ts-check
// What was used, as stacks of coins on a plate that says the same as a number.
import { from } from "../../facts.js";
import * as coins from "./coins.js";

export const kinds = { coins };

/** What cost nothing has no coins. Then the plate says how many tokens, and that is all. */
export default from({
  usage: ({ cost, tokens }) => {
    const [number = "", ...words] = String(tokens ?? "").split(" ");
    if (cost) return [{ kind: "coins", props: { large: String(cost), small: String(tokens ?? ""), stacks: coins.stacks(String(cost)) } }];
    return number && number !== "0" ? [{ kind: "coins", props: { large: number, small: words.join(" "), stacks: coins.stacks("") } }] : [];
  },
});
