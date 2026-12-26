// @ts-check
// A stack for each digit of the amount, the most valuable coins first. Ten of one kind become one of the next, so no stack ever
// has more than nine, and none is higher than its place.

export const LEAVE_MS = 400;
/** So many stacks have room. Of a larger amount the smallest coins are left out. */
export const STACKS = 5, MOST = 9;

/** How many coins of each value, the least valuable last. They are the digits of the words that are shown, so both always agree.
 * @param {string} cost @returns {number[]} */
export function stacks(cost) {
  const digits = (/\d+(?:\.\d+)?/.exec(cost)?.[0] ?? "").replace(".", "").replace(/^0+/, "");
  return Array.from({ length: STACKS }, (_, i) => Number(digits.slice(0, STACKS).padStart(STACKS, "0")[i]));
}

/** @param {HTMLElement} el @param {any} props */
export default function coins(el, { large, small, stacks: counts }) {
  if (!el.firstChild) {
    const table = document.createElement("div");
    for (let i = 0; i < STACKS; i++) {
      const stack = document.createElement("span");
      for (let n = 0; n < MOST; n++) {
        const coin = document.createElement("i");
        coin.style.setProperty("--nth", String(n));
        stack.append(coin);
      }
      table.append(stack);
    }
    const plate = document.createElement("p");
    plate.append(...["b", "small"].map((tag) => document.createElement(tag)));
    el.append(table, plate);
  }
  const [table, plate] = el.children;
  const first = counts.findIndex((/** @type {number} */ count) => count > 0);
  [...table.children].forEach((stack, i) => {
    stack.toggleAttribute("data-none", first < 0 || i < first);
    [...stack.children].forEach((coin, n) => coin.toggleAttribute("data-on", n < counts[i]));
  });
  el.style.setProperty("--letters", String([...large].length + 0.7 * [...small].length));
  plate.children[0].textContent = large;
  plate.children[1].textContent = small;
}
