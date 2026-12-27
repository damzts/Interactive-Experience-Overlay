// @ts-check
// What floats: words, and below them a body that is as high as the share. All of them find their places together, because each needs room.
import { happened } from "../../kit.js";
import card from "../card.js";
import { picture } from "../face.js";

/** As long as it takes to sink. */
export const LEAVE_MS = 600;
/** Lengths are in --u. How high a full share stands, how deep all go in, and what is between two and at the ends. */
const HIGH = 9, DIPS = 0.2, KEEL = 2.2, APART = 1.6;
/** How far below its place one begins and ends. */
const SUNK = 9;

/** @typedef {{ x: number, y: number, up: number, share: number, tilt: number }} Afloat */
/** @type {WeakMap<HTMLElement, Afloat>} */
const afloat = new WeakMap();

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function float(el, props) {
  if (!el.firstChild) el.innerHTML = '<div class="body"></div><div class="face"></div><div class="head"></div>';
  const head = /** @type {HTMLElement} */ (el.children[2]);
  picture(el, /** @type {HTMLElement} */ (el.children[1]), props.src ?? "");
  el.style.setProperty("--who", props.color ?? "");
  el.dataset.of = String(props.of ?? "");
  if (props.call === undefined) card(head, props);
  else {
    if (!head.firstChild) head.append(...["b", "strong", "span"].map((tag) => document.createElement(tag)));
    [props.call, props.count, props.text].forEach((one, i) => { head.children[i].textContent = String(one ?? ""); });
  }
  el.dataset.tone = String(props.tone ?? "");
  el.dataset.first = String(props.first);
  for (const name of ["large", "wide", "brief"]) el.toggleAttribute(`data-${name}`, Boolean(props[name]));
  el.toggleAttribute("data-answer", props.call !== undefined);
  const share = Math.min(1, Math.max(0, Number(props.share) || 0)), mine = afloat.get(el);
  if (mine) mine.share = share;
  else afloat.set(el, { x: NaN, y: NaN, up: 0, share, tilt: 0 });
}

/** Which of these become small so that all have room, by their widths, and which are out because even that is not enough. The least
 * important goes first, and one always stays. @param {{ large: number, small: number, first: number }[]} all @param {number} room
 * @returns {("large" | "small" | "out")[]} */
export function shrink(all, room) {
  /** @type {("large" | "small" | "out")[]} */
  const sizes = all.map(() => "large");
  let sum = all.reduce((was, { large }) => was + large, 0);
  const last = all.map((_, i) => i).sort((a, b) => all[b].first - all[a].first || b - a);
  for (const i of last) {
    if (sum <= room) break;
    if (all[i].small >= all[i].large) continue;
    sizes[i] = "small";
    sum -= all[i].large - all[i].small;
  }
  for (const i of last.slice(0, -1)) {
    if (sum <= room) break;
    sum -= all[i][sizes[i] === "small" ? "small" : "large"];
    sizes[i] = "out";
  }
  return sizes;
}

/** For which change and which width those of each box were arranged. @type {WeakMap<HTMLElement, string>} */
const known = new WeakMap();

/** @param {HTMLElement} box @param {HTMLElement[]} all @param {number} room @param {number} u */
function fit(box, all, room, u) {
  const key = `${happened()} ${room} ${all.length}`;
  if (key === known.get(box)) return;
  known.set(box, key);
  const widths = (/** @type {boolean} */ small) => {
    for (const el of all) el.toggleAttribute("data-small", small);
    return all.map((el) => el.offsetWidth + APART * u);
  };
  const little = widths(true), large = widths(false);
  shrink(all.map((el, i) => ({ large: large[i], small: little[i], first: Number(el.dataset.first) })), room)
    .forEach((size, i) => {
      all[i].toggleAttribute("data-small", size === "small");
      all[i].toggleAttribute("data-out", size === "out");
    });
}

/** Moves all of them on by `dt` seconds. True while one is on its way.
 * @param {HTMLElement} box @param {number} u In pixels. @param {(x: number) => number} level How high the water is there, in pixels both. @param {number} dt */
export function carry(box, u, level, dt) {
  const every = /** @type {HTMLElement[]} */ ([...box.querySelectorAll(":scope > .float")]).sort((a, b) => Number(a.style.order) - Number(b.style.order));
  const stays = every.filter((el) => !("leaving" in el.dataset));
  const width = box.clientWidth, high = box.clientHeight;
  fit(box, stays, width - APART * u, u);
  const here = stays.filter((el) => !("out" in el.dataset));
  const sizes = new Map(every.map((el) => [el, { w: el.offsetWidth, h: el.offsetHeight }]));
  const sum = here.reduce((was, el) => was + (sizes.get(el)?.w ?? 0) + APART * u, -APART * u);
  let next = Math.max(APART * u, (width - sum) / 2), busy = false;
  for (const el of every) {
    const mine = afloat.get(el), { w, h } = sizes.get(el) ?? { w: 0, h: 0 };
    if (!mine) continue;
    const leaves = !here.includes(el);
    const x = leaves && !Number.isNaN(mine.x) ? mine.x : next;
    if (!leaves) next += w + APART * u;
    if (Number.isNaN(mine.x)) Object.assign(mine, { x, y: "live" in el.dataset ? level(x + w / 2) - SUNK * u : NaN });
    const near = (/** @type {number} */ speed) => 1 - Math.exp(-speed * dt);
    const middle = mine.x + w / 2, side = w * 0.4;
    const [left, right] = [level(middle - side), level(middle + side)];
    // Nearer to its highest side than to its middle, so that the water does not go over the words.
    const carried = (left + right + 2 * Math.max(left, level(middle), right)) / 4, up = mine.share * HIGH * u;
    mine.up += (up - mine.up) * near(4);
    // The words stay in the box, however high the water is.
    const y = leaves ? -SUNK * u - h : Math.min(high - h - 0.3 * u, carried + mine.up - DIPS * u);
    if (Number.isNaN(mine.y)) [mine.y, mine.up] = [y, up];
    const tilt = Math.max(-3, Math.min(3, (Math.atan2(left - right, 2 * side || 1) * 90) / Math.PI));
    mine.x += (x - mine.x) * near(7);
    mine.y += (y - mine.y) * near(leaves ? 4 : 9);
    mine.tilt += (tilt - mine.tilt) * near(6);
    busy ||= Math.abs(x - mine.x) > 0.3 || Math.abs(y - mine.y) > 0.3 || Math.abs(up - mine.up) > 0.3;
    el.style.transform = `translate(${mine.x.toFixed(1)}px, ${(high - mine.y - h).toFixed(1)}px) rotate(${mine.tilt.toFixed(2)}deg)`;
    const body = /** @type {HTMLElement} */ (el.firstElementChild);
    body.style.height = `${(mine.up + KEEL * u).toFixed(1)}px`;
  }
  return busy;
}
