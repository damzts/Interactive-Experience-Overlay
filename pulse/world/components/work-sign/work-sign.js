// @ts-check
// That Claude works, as a sign that moves. It may say which kind of work, and never what is thought.
import { from } from "../../facts.js";

/** As long as the fade in work-sign.css. */
const LEAVE_MS = 400;

/** @param {HTMLElement} el @param {Record<string, any>} props */
function sign(el, { title }) {
  if (!el.firstChild) {
    const square = document.createElement("div");
    square.append(...[0, 1, 2].map(() => document.createElement("i")));
    el.append(square, document.createElement("b"));
  }
  el.children[1].textContent = title;
}

export const kinds = { sign: { default: sign, LEAVE_MS } };
export default from({ work: ({ title }) => [{ kind: "sign", props: { title: String(title ?? "") } }] });
