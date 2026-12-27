// @ts-check
// A row of wheels, one for each digit. Whatever is no digit stands still between them.

export const LEAVE_MS = 400;
/** Digits on a wheel, and so many degrees from one to the next. */
const DIGITS = 10, APART = 36;

/** How far a wheel is turned, in digits, so that it shows `digit`. It only goes on, as that of a car does.
 * @param {number} turned @param {number} digit */
export const next = (turned, digit) => turned + ((((digit - turned) % DIGITS) + DIGITS) % DIGITS);

/** @param {HTMLElement} el @param {any} props */
export default function wheels(el, { large, small }) {
  if (!el.firstChild) el.append(...["div", "small"].map((tag) => document.createElement(tag)));
  const [row, line] = /** @type {HTMLElement[]} */ ([...el.children]);
  const letters = [...large];
  // From the right, so a digit keeps its wheel when another one comes in front.
  while (row.children.length > letters.length) row.firstElementChild?.remove();
  while (row.children.length < letters.length) row.prepend(document.createElement("span"));
  letters.forEach((letter, i) => show(/** @type {HTMLElement} */ (row.children[i]), letter));
  // The stylesheet makes a long one smaller.
  el.style.setProperty("--letters", String(letters.length));
  line.textContent = small;
}

/** @param {HTMLElement} place @param {string} letter */
function show(place, letter) {
  const digit = /^[0-9]$/.test(letter);
  if (!digit) {
    place.className = "still";
    place.textContent = letter;
    return;
  }
  if (place.className !== "wheel") {
    place.className = "wheel";
    place.replaceChildren(document.createElement("i"));
    for (let n = 0; n < DIGITS; n++) {
      const side = document.createElement("b");
      side.textContent = String(n);
      side.style.setProperty("--side", `${n * APART}deg`);
      place.children[0].append(side);
    }
    place.dataset.turned = letter;
  }
  place.dataset.turned = String(next(Number(place.dataset.turned), Number(letter)));
  /** @type {HTMLElement} */ (place.children[0]).style.setProperty("--turned", `${-APART * Number(place.dataset.turned)}deg`);
}
