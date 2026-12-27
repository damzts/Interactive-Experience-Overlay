// @ts-check
// What circles the core: a mote for each message, for a while, and a ring of them for a raid. In the wet they drip.
import { air, animate } from "../../kit.js";

/** More would be a ring. The oldest makes room. */
export const MOST = 14, RAIDERS = 24;
export const STAYS_MS = 30_000;
const COMES_MS = 1400, GOES_MS = 900;
/** The orbits of messages, that of a raid, and where the core takes in what is over. */
const LANES = [82, 88, 85, 91], RAID = 95.5, CORE = 34, TAIL = 0.24;
/** How many drops a mote loses in a second, and how fast one falls faster. */
const DRIPS = 0.5, FALLS = 130;

/** @typedef {{ turn: number, lane: number, speed: number, since: number, until: number, raid: string }} Mote */
const ease = (/** @type {number} */ k) => 1 - (1 - Math.min(1, Math.max(0, k))) ** 3;

/** Those that circle now, without a picture of them. */
export function swarm() {
  /** @type {Mote[]} */
  let all = [];
  /** @type {{ x: number, y: number, speed: number }[]} */
  let drops = [];
  let heard = NaN, came = 0, raid = "";
  const end = (/** @type {Mote} */ one, /** @type {number} */ now) => { one.until = Math.min(one.until, now); };
  return {
    /** The first count is no news: a page that was opened later does not know who came. @param {any} props @param {number} now */
    hear({ messages, raid: next, viewers }, now) {
      for (let i = Math.min(MOST, messages - heard || 0); i > 0; i--, came++) {
        all.push({ turn: Math.PI + came * 0.7, lane: LANES[came % 4], speed: 0.42 + 0.05 * (came % 3), since: now, until: now + STAYS_MS, raid: "" });
      }
      heard = messages;
      all.filter((one) => !one.raid && one.until > now).slice(0, -MOST).forEach((one) => end(one, now));
      if (next === raid) return;
      for (const one of all) if (one.raid) end(one, now);
      raid = next;
      const many = next ? Math.min(RAIDERS, viewers) : 0;
      for (let i = 0; i < many; i++) all.push({ turn: Math.PI + (2 * Math.PI * i) / many, lane: RAID, speed: 0.3, since: now + 45 * i, until: Infinity, raid: next });
    },
    /** @param {number} dt @param {number} now @param {number} wet */
    step(dt, now, wet) {
      all = all.filter((one) => now < one.until + GOES_MS);
      const seen = all.map((one) => {
        const come = ease((now - one.since) / COMES_MS), gone = Math.max(0, (now - one.until) / GOES_MS) ** 2;
        one.turn += one.speed * dt * (1 + 3 * (1 - come) + 3 * gone);
        const far = one.lane + (CORE - one.lane) * gone;
        const spot = { x: far * Math.cos(one.turn), y: far * Math.sin(one.turn), far, turn: one.turn, size: come * (1 - 0.7 * gone), raid: Boolean(one.raid) };
        if (come === 1 && !gone && Math.random() < wet * DRIPS * dt) drops.push({ x: spot.x, y: spot.y, speed: 0 });
        return spot;
      });
      for (const drop of drops) drop.y += (drop.speed += FALLS * dt) * dt;
      // Before the edge, so that none is cut off there.
      drops = drops.filter(({ y }) => y < 96);
      return { seen, drops };
    },
  };
}

const n = (/** @type {number} */ x) => x.toFixed(2);
const dot = (/** @type {number} */ x, /** @type {number} */ y, /** @type {number} */ r) => `M${n(x - r)} ${n(y)}a${n(r)} ${n(r)} 0 1 0 ${n(2 * r)} 0a${n(r)} ${n(r)} 0 1 0 ${n(-2 * r)} 0`;

/** @type {WeakMap<HTMLElement, ReturnType<typeof swarm>>} */
const swarms = new WeakMap();

/** The page calls this for every change on the stage. @param {HTMLElement} el @param {any} props */
export default function motes(el, props) {
  let mine = swarms.get(el);
  if (!mine) {
    swarms.set(el, (mine = swarm()));
    el.innerHTML = `<svg viewBox="-100 -100 200 200"><circle r="${LANES[1]}"/>${'<path class="tails"/><path class="tails raid"/><path/><path class="raid"/><path class="drops"/>'}</svg>`;
    const paths = [...el.querySelectorAll("path")], all = mine;
    animate(el, (dt, now) => {
      const { seen, drops } = all.step(dt, now, air("wet"));
      for (const raid of [false, true]) {
        const these = seen.filter((one) => one.raid === raid), i = Number(raid);
        paths[i].setAttribute("d", these.map(({ x, y, far, turn, size }) => {
          const back = turn - TAIL * size * (raid ? 0.5 : 1);
          return `M${n(far * Math.cos(back))} ${n(far * Math.sin(back))}A${n(far)} ${n(far)} 0 0 1 ${n(x)} ${n(y)}`;
        }).join(""));
        paths[2 + i].setAttribute("d", these.map(({ x, y, size }) => dot(x, y, (raid ? 2.7 : 3.1) * size)).join(""));
      }
      paths[4].setAttribute("d", drops.map(({ x, y }) => dot(x, y, 1.3)).join(""));
      return seen.length + drops.length > 0;
    });
  }
  mine.hear(props, performance.now());
}
