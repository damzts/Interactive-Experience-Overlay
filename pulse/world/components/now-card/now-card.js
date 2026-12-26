// What the host says is on: one line with the title, and for how long it has been on.
import { from } from "../../facts.js";
import * as now from "./now.js";

export const kinds = { now };
export default from({ now: ({ text }) => (text ? [{ kind: "now" }] : []) });
