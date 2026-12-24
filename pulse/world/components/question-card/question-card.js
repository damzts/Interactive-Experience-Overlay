// The question of a viewer, in a window.
import { from } from "../../facts.js";
import * as window from "../../kinds/window.js";

export const kinds = { window };
export default from({ question: () => [{ kind: "window" }] });
