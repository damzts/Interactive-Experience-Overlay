// @ts-check
// The line. It stands still while all fits. Otherwise the first item passes out on the left, and then comes in again on the right.
// Only between two items is anything put elsewhere, so nothing that is being read jumps.

export const LEAVE_MS = 400;
/** How far it goes in a second, in heights of its letters. */
const SPEED = 3;
/** As long as the others take to close up when an item has gone. */
const CLOSE_MS = 500;

/** @typedef {{ id: string, mark: string, title?: any, text?: any, tone: string }} Item */
/** What each line has to say, and whether it moves now. @type {WeakMap<HTMLElement, { items: Item[], busy: boolean }>} */
const lines = new WeakMap();

/** The page calls this for every change on the stage. @param {HTMLElement} el @param {any} props */
export default function line(el, { items }) {
  let mine = lines.get(el);
  if (!mine) {
    lines.set(el, (mine = { items, busy: false }));
    el.innerHTML = "<div><div></div></div>";
    // The theme may bring other letters, and OBS another width.
    const sizes = new ResizeObserver(() => go(el));
    for (const part of el.querySelectorAll("div")) sizes.observe(part);
  }
  mine.items = items;
  const track = trackOf(el), there = new Map(track.map((one) => [one.dataset.id, one]));
  for (const item of items) {
    const old = there.get(item.id);
    there.delete(item.id);
    // The one that passes keeps its words until it is out, because another width would move all the others.
    if (old && old === track[0] && mine.busy) continue;
    say(old ?? add(el, item.id), item);
  }
  for (const one of there.values()) one.toggleAttribute("data-gone", true);
  go(el);
}

/** @param {HTMLElement} el */
const inner = (el) => /** @type {HTMLElement} */ (el.firstElementChild?.firstElementChild);
/** @param {HTMLElement} el */
const trackOf = (el) => /** @type {HTMLElement[]} */ ([...inner(el).children]);

/** @param {HTMLElement} el @param {string} id */
function add(el, id) {
  const one = document.createElement("p");
  one.dataset.id = id;
  one.append(...["i", "b", "span"].map((tag) => document.createElement(tag)));
  inner(el).append(one);
  return one;
}

/** @param {HTMLElement} one @param {Item} item */
function say(one, { mark, title, text, tone }) {
  one.removeAttribute("data-gone");
  one.dataset.tone = tone;
  [mark, title, text].forEach((words, i) => { one.children[i].textContent = String(words ?? ""); });
}

/** What the line does next, unless it is still at something. @param {HTMLElement} el */
function go(el) {
  const mine = lines.get(el), track = inner(el), all = trackOf(el);
  if (!mine || mine.busy || !el.isConnected || !all.length) return;
  const room = /** @type {HTMLElement} */ (el.firstElementChild).clientWidth;
  const then = (/** @type {() => void} */ change) => () => { change(); mine.busy = false; line(el, mine); };
  const gone = all.filter((one) => "gone" in one.dataset);
  if (gone.length) {
    mine.busy = true;
    for (const one of gone) Object.assign(one.style, { marginLeft: "0", marginRight: `${-one.offsetWidth}px` });
    setTimeout(then(() => gone.forEach((one) => one.remove())), CLOSE_MS);
  } else if (all.reduce((sum, one) => sum + one.offsetWidth, 0) <= room) {
    for (const one of all) one.style.marginLeft = "0";
  } else {
    mine.busy = true;
    const [first] = all, far = first.offsetLeft + first.offsetWidth;
    const pass = track.animate([{ translate: 0 }, { translate: `${-far}px` }], (1000 * far) / (SPEED * parseFloat(getComputedStyle(track).fontSize)));
    pass.onfinish = then(() => {
      // Never in the middle of the picture, however little follows it.
      first.style.marginLeft = `${Math.max(0, room - (track.offsetWidth - far))}px`;
      track.append(first);
    });
  }
}
