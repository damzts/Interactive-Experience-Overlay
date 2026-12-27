// @ts-check
// What was used, on wheels of digits like those of a counter in a car.
import { from } from "../../facts.js";
import * as wheels from "./wheels.js";

export const kinds = { wheels };

/** What cost nothing has no amount. Then the number of tokens is on the wheels, and its word stays below. */
export default from({
  usage: ({ cost, tokens }) => {
    const [number = "", ...words] = String(tokens ?? "").split(" ");
    if (cost) return [{ kind: "wheels", props: { large: String(cost), small: String(tokens ?? "") } }];
    return number && number !== "0" ? [{ kind: "wheels", props: { large: number, small: words.join(" ") } }] : [];
  },
});
