// @ts-check
// How something hangs from a place, on two cords. It swings, it pulls on what it hangs from, and it never covers what
// already hangs there. Without the place it stays where world.css puts it.
import { air, animate, place } from "./kit.js";

/** The room for news, at the right end. */
export const NEWS = 57;
const DROPS_MS = 800, LIFTS_MS = 400, HOOK = 0.36, SWING = 30, DRAG = 2.4, MOST = 0.24;

/** @typedef {object} Way
 * @property {string} on The name of the place.
 * @property {(from: number, to: number) => { x: number, w: number }} spot Its middle and its width, on a place that goes from
 *   `from` to `to`.
 * @property {number} cord How long the cords are.
 * @property {() => number} weight How hard it pulls. About 200 to 1,000.
 * @property {number} [sway] How much it swings, from 0 to 1. With 0 it only goes up and down, and what is in it may hang by itself.
 * @property {() => number} [low] How much lower than its cords it hangs.
 * @property {number} [opens] It does not drop, but opens where it hangs. After so many milliseconds it has cords and a weight.
 * @property {number} [waits] How many milliseconds it stays after its end.
 * @property {() => boolean} [gone] Whether it is on its way out. */
/** `rest` is where its upper edge is once it has dropped.
 * @typedef {{ x: number, w: number, rest: number, height: number, down: boolean, way: Way }} Hung */
/** What hangs now, in the order in which it came. @type {Map<HTMLElement, Hung>} */
const hung = new Map();

const ease = {
  drop: (/** @type {number} */ k) => (k >= 1 ? 1 : 1 - Math.exp(-7 * k) * Math.cos(7 * k)),
  lift: (/** @type {number} */ k) => 1 - Math.min(1, Math.max(0, k)) ** 2,
};

/** Where something ends that needs `room` beside the news. On a narrow picture there is no such room, and it hangs lower instead.
 * @param {number} from @param {number} to @param {number} room */
export const beside = (from, to, room) => (to - NEWS - 2 - from >= room ? to - NEWS - 2 : to);

/** How far down the things above it reach at `x`. @param {Hung} me @param {number} from @param {number} to */
function above(me, from, to) {
  let low = -Infinity;
  for (const other of hung.values()) {
    if (other === me) break;
    if (other.down && other.x - other.w / 2 < to - 0.1 && other.x + other.w / 2 > from + 0.1) low = Math.max(low, other.rest + other.height);
  }
  return low;
}

let untidy = false;
/** Clears the chat once all that hangs has moved, and before the frame is drawn. */
function tidy() {
  if (!untidy) queueMicrotask(clear);
  untidy = true;
}

/** Hides the lines of chat that something hangs over, so that both can be read. The newest are the last to go. */
function clear() {
  untidy = false;
  const u = innerHeight / 100, down = [...hung.values()].filter((one) => one.down);
  for (const line of /** @type {NodeListOf<HTMLElement>} */ (document.querySelectorAll("#chat > .text"))) {
    const { left, right, top } = line.getBoundingClientRect();
    line.toggleAttribute("data-under", down.some((one) => {
      const shared = Math.min(right / u, one.x + one.w / 2) - Math.max(left / u, one.x - one.w / 2);
      return shared > 2 && top / u < one.rest + one.height + 0.5;
    }));
  }
}

/** Hangs `el` up. Call it as often as you like: only the first time counts. It gives a way to know where a spot on its
 * upper edge is, `dx` from the middle, and one to give it a push.
 * @param {HTMLElement} el @param {Way} way @param {boolean} live Whether it came just now, so that it is seen to drop. */
export function hang(el, way, live) {
  /** @type {Hung} */
  const me = { x: 0, w: 0, rest: 0, height: 0, down: false, way };
  const { sway = 1, opens = 0, waits = 0, gone = () => "leaving" in el.dataset } = way;
  const comes = opens || DROPS_MS, goes = waits + LIFTS_MS;
  const cords = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  cords.setAttribute("viewBox", "0 0 100 100");
  cords.setAttribute("class", "cords");
  cords.innerHTML = '<path stroke="var(--under)" stroke-width="0.75" opacity="0.75"/><path stroke="var(--wire)" stroke-width="0.3"/>';
  /** They are also who holds on to the place. */
  const lines = /** @type {any[]} */ ([...cords.children]);
  const first = place(way.on);
  if (first) Object.assign(me, way.spot(...first.ends()));
  let a = 0, va = 0, wide = 0, top = 0, tilt = NaN, low = NaN, k = 0, from = 0, start = 0, up = !live, holds = false, fresh = false;
  const measure = () => { me.height = (100 * el.offsetHeight) / innerHeight; };
  new ResizeObserver(() => { measure(); animate(el, step, end); }).observe(el);

  function off(/** @type {import("./kit.js").Place | undefined} */ to) {
    lines.forEach((hook) => to?.free(hook));
    if (holds) to?.touch(me.x, -70);
    holds = false;
  }
  function end() {
    hung.delete(el);
    off(place(way.on));
    tidy();
  }

  /** @type {import("./kit.js").Step} */
  function step(dt, now) {
    const to = place(way.on);
    if (!to) {
      if (el.hasAttribute("data-hung")) {
        el.removeAttribute("data-hung");
        el.removeAttribute("data-lifts");
        el.style.transform = el.style.width = el.style.left = el.style.top = "";
        wide = 0;
        hung.delete(el);
        tidy();
      }
      return false;
    }
    if (up === gone()) {
      up = !up;
      [start, from] = [now, k];
      if (up) hung.delete(el);
      fresh = up;
      el.toggleAttribute("data-lifts", !up);
    }
    if (!hung.has(el)) hung.set(el, me);
    if (!el.hasAttribute("data-hung")) {
      el.setAttribute("data-hung", "");
      el.append(cords);
      if (!start) k = up ? 1 : 0;
    }
    if (start && up) k = opens ? 1 : ease.drop((now - start) / DROPS_MS);
    else if (start) k = from * ease.lift((now - start - waits) / LIFTS_MS);
    const ready = !opens || !start || !up;
    me.down = up;
    if (!k && !up) {
      off(to);
      el.style.visibility = "hidden";
      tidy();
      return false;
    }
    el.style.visibility = "";

    const spot = way.spot(...to.ends()), side = spot.w * HOOK;
    if (spot.w !== wide) {
      wide = spot.w;
      el.style.width = `calc(${spot.w.toFixed(2)} * var(--u))`;
      measure();
    }
    Object.assign(me, spot);
    const [, left] = to.at(me.x - side), [, right] = to.at(me.x + side), base = (left + right) / 2;
    const want = Math.max(way.cord + (way.low?.() ?? 0), above(me, me.x - me.w / 2, me.x + me.w / 2) + way.cord - base);
    low = Number.isNaN(low) || !k ? want : low + (want - low) * (1 - Math.exp(-8 * dt));
    if (Math.abs(want - low) < 0.02) low = want;
    me.rest = base + low;
    top = base + low * k - (1 - k) * (me.height + base + 3);

    // The weight comes when it has dropped, and the place shakes.
    if (up && ready && k > 0.6) {
      lines.forEach((hook, i) => to.hold(hook, me.x + (i ? side : -side), way.weight() / 2));
      if (fresh) {
        to.touch(me.x, 60);
        va += 0.6 * sway;
      }
      [holds, fresh] = [true, false];
    } else if (!up && holds) off(to);
    if (!Number.isNaN(tilt)) va += (right - left - tilt) * 0.12 * sway;
    tilt = right - left;
    const lean = air.wind * sway * (0.07 + 0.03 * Math.sin(now / 610));
    va += dt * (SWING * (lean - a) - DRAG * va);
    a = Math.min(MOST, Math.max(-MOST, a + dt * va));
    const swings = Math.abs(va) + Math.abs(a - lean) > 0.004;
    if (!swings) [a, va] = [lean, 0];

    draw(ready ? [left, right] : [], side);
    tidy();
    if (start && now - start > (up ? comes : goes)) start = 0;
    return swings || start > 0 || low !== want;
  }

  /** @param {number[]} ends @param {number} side */
  function draw(ends, side) {
    // On whole pixels, so that text is sharp.
    const px = (/** @type {number} */ n) => Math.round((n * innerHeight) / 100);
    const [x, y] = [px(me.x - me.w / 2), px(top)];
    // Whatever has a transform carries along all that is in it.
    if (sway) el.style.transform = `translate(${x}px, ${y}px) rotate(${a.toFixed(4)}rad)`;
    else [el.style.left, el.style.top] = [`${x}px`, `${y}px`];
    const [cos, sin] = [Math.cos(a), Math.sin(a)];
    const d = ends.map((y, i) => {
      const dx = i ? side : -side, x = me.x + dx, dy = Math.max(y, above(me, x, x)) - top;
      return dy < 0 ? `M${(cos * dx + sin * dy).toFixed(2)} ${(cos * dy - sin * dx).toFixed(2)}L${dx.toFixed(2)} 0` : "";
    }).join("");
    lines.forEach((line) => line.setAttribute("d", d));
  }

  animate(el, step, end);
  return {
    /** @param {number} dx @returns {[number, number]} */
    at: (dx) => [me.x + Math.cos(a) * dx, top + Math.sin(a) * dx],
    width: () => me.w,
    push: (/** @type {number} */ force) => void (va += force),
  };
}

