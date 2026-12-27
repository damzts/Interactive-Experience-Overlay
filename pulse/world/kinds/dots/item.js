// @ts-check
// Something to read below the lamps. It makes room for itself and gives it back. A small one is its title and one line.
import card from "../card.js";

/** As long as it takes to close. */
export const LEAVE_MS = 350;

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function item(el, props) {
  if (!el.firstChild) {
    const inner = document.createElement("div");
    inner.append(...["said", "rows"].map((name) => Object.assign(document.createElement("div"), { className: name })));
    el.append(inner);
  }
  const [said, rows] = /** @type {HTMLElement[]} */ ([.../** @type {Element} */ (el.firstElementChild).children]);
  card(said, props);
  el.dataset.tone = String(props.tone ?? "");
  el.dataset.of = String(props.of);
  el.style.setProperty("--who", props.color ?? "");
  el.toggleAttribute("data-small", Boolean(props.small));
  /** @type {{ call: string, text: string }[]} */
  const answers = props.rows ?? [];
  rows.replaceChildren(...answers.map(({ call, text }) => {
    const row = document.createElement("p");
    row.append(...[["b", call], ["span", text]].map(([tag, words]) => Object.assign(document.createElement(tag), { textContent: String(words) })));
    return row;
  }));
}
