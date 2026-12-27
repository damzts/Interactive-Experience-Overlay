// One thing with its title, its words, its answers and how far it is. It makes room for itself and gives it back. A small one is its title and one line.
import card from "./card.js";

/** As long as it takes to close. */
export const LEAVE_MS = 350;

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function item(el, props) {
  if (!el.firstChild) el.innerHTML = '<div><div class="said"></div><div class="rows"></div><i></i></div>';
  const [said, rows, bar] = /** @type {HTMLElement[]} */ ([.../** @type {Element} */ (el.firstElementChild).children]);
  card(said, props);
  el.dataset.tone = String(props.tone ?? "");
  el.dataset.of = String(props.of ?? "");
  el.style.setProperty("--who", props.color ?? "");
  el.toggleAttribute("data-small", Boolean(props.small));
  el.toggleAttribute("data-large", Boolean(props.large));
  bar.hidden = typeof props.used !== "number";
  bar.style.setProperty("--part", String(Math.min(1, props.used ?? 0)));
  /** @type {{ call: string, text: string, count: number, won: boolean, color?: string }[]} */
  const answers = props.rows ?? [], most = Math.max(1, ...answers.map(({ count }) => count));
  while (rows.children.length > answers.length) rows.lastElementChild?.remove();
  answers.forEach(({ call, text, count, won, color }, i) => {
    const row = /** @type {HTMLElement} */ (rows.children[i] ?? rows.appendChild(document.createElement("p")));
    if (!row.firstChild) row.append(...["b", "span", "strong"].map((tag) => document.createElement(tag)));
    [call, text, count].forEach((one, n) => { row.children[n].textContent = String(one); });
    row.style.setProperty("--part", String(count / most));
    row.toggleAttribute("data-won", won);
    row.style.setProperty("--who", color ?? "");
  });
}
