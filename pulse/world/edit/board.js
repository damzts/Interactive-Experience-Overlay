// @ts-check
// The canvas in the middle: the page as OBS shows it, and a box over each component to drag it by.
import { kept } from "./model.js";
import { dragged, linesOf } from "./snap.js";

/** @typedef {import("../layout.js").At} At */
/** @typedef {import("../layout.js").View} View */
/** @typedef {import("./model.js").Listed} Listed */
/** @typedef {{ show: (layout: any) => void, play: (name: string, cast: any[]) => void, wear: (theme: string) => void, dress: (looks: any) => void }} Stage */

/** So near, in pixels of the screen, a line pulls. */
const REACH = 7;
const PULLS = /** @type {const} */ ([[-1, -1], [0, -1], [1, -1], [1, 0], [1, 1], [0, 1], [-1, 1], [-1, 0]]);
const el = (/** @type {string} */ id) => /** @type {HTMLElement} */ (document.getElementById(id));

/** A page that shows made-up facts, as large as it says, and seen as large as there is room. @param {HTMLElement} home @param {string} query @param {(stage: Stage) => void} ready */
export function frame(home, query, ready) {
  const page = document.createElement("iframe");
  page.src = `/edit/stage.html?try&${query}`;
  page.tabIndex = -1;
  page.title = "Preview";
  page.addEventListener("load", () => {
    const inside = /** @type {any} */ (page.contentWindow);
    if (inside.stage) ready(inside.stage);
    else inside.addEventListener("staged", () => ready(inside.stage), { once: true });
  });
  home.replaceChildren(page);
  return page;
}

/** @param {{ pick: (name: string | null) => void, preview: (name: string, at: At) => void, place: (name: string, at: At) => void }} say What the owner does. */
export function board(say) {
  /** @type {View | null} */
  let view = null;
  /** @type {Listed[]} */
  let all = [];
  let scale = 1;
  /** @type {string | null} */
  let picked = null;
  /** @type {HTMLIFrameElement | null} */
  let page = null;
  let dragging = false;

  function fit() {
    if (!view) return;
    const room = el("room"), [wide, high] = view.canvas;
    scale = Math.max(0.05, Math.min((room.clientWidth - 48) / wide, (room.clientHeight - 48) / high));
    Object.assign(el("board").style, { width: `${wide * scale}px`, height: `${high * scale}px` });
    if (page) Object.assign(page.style, { width: `${wide}px`, height: `${high}px`, transform: `scale(${scale})` });
  }
  new ResizeObserver(fit).observe(el("room"));

  /** @param {number | null} x @param {number | null} y */
  function guide(x, y) {
    el("down").hidden = x === null;
    el("along").hidden = y === null;
    el("down").style.left = `${x}%`;
    el("along").style.top = `${y}%`;
  }
  guide(null, null);

  /** @param {HTMLElement} box @param {At} at */
  const put = (box, at) => Object.assign(box.style, { left: `${at.x}%`, top: `${at.y}%`, width: `${at.width}%`, height: `${at.height}%` });

  /** @param {PointerEvent} e @param {HTMLElement} box @param {string} name @param {import("./snap.js").Pull | null} pull */
  function drag(e, box, name, pull) {
    if (e.button || !view) return;
    e.preventDefault();
    e.stopPropagation();
    box.focus();
    say.pick(name);
    const from = view.components.find((one) => one.name === name)?.at;
    if (!from) return;
    const lines = linesOf(view.components.filter((one) => one.name !== name).map(({ at }) => at)), scales = all.find((one) => one.name === name)?.scales;
    const { width, height } = el("board").getBoundingClientRect(), start = [e.clientX, e.clientY];
    let at = from;
    dragging = true;
    box.setPointerCapture(e.pointerId);
    const move = (/** @type {PointerEvent} */ now) => {
      const by = { dx: (100 * (now.clientX - start[0])) / width, dy: (100 * (now.clientY - start[1])) / height };
      const reach = now.altKey ? { x: 0, y: 0 } : { x: (100 * REACH) / width, y: (100 * REACH) / height };
      const next = dragged(from, pull, { ...by, reach, lines, keeps: Boolean(scales) !== now.shiftKey });
      at = kept(next.at);
      put(box, at);
      guide(next.x, next.y);
      say.preview(name, at);
    };
    const end = () => {
      dragging = false;
      box.removeEventListener("pointermove", move);
      box.removeEventListener("pointerup", end);
      box.removeEventListener("pointercancel", end);
      guide(null, null);
      if (at !== from) say.place(name, at);
    };
    box.addEventListener("pointermove", move);
    box.addEventListener("pointerup", end);
    box.addEventListener("pointercancel", end);
  }

  /** @param {string} name */
  function made(name) {
    const box = document.createElement("div");
    box.tabIndex = 0;
    box.dataset.name = name;
    box.setAttribute("role", "button");
    box.setAttribute("aria-label", `${name}. Move it with the arrow keys`);
    box.append(document.createElement("span"));
    /** @type {HTMLElement} */ (box.firstChild).textContent = name;
    for (const [x, y] of PULLS) {
      const handle = document.createElement("i");
      handle.dataset.pull = `${"nxs"[y + 1]}${"wxe"[x + 1]}`.replaceAll("x", "");
      handle.addEventListener("pointerdown", (e) => drag(e, box, name, { x, y }));
      box.append(handle);
    }
    box.addEventListener("pointerdown", (e) => drag(e, box, name, null));
    box.addEventListener("focus", () => { if (picked !== name) say.pick(name); });
    return box;
  }

  el("room").addEventListener("pointerdown", (e) => { if (!(/** @type {HTMLElement} */ (e.target).closest("[data-name]"))) say.pick(null); });

  return {
    get dragging() { return dragging; },
    /** Another view needs another page. @param {string} name @param {(stage: Stage) => void} ready */
    open(name, ready) { page = frame(el("stage"), `view=${name}`, ready); },
    /** @param {View | null} now @param {Listed[]} listed @param {string | null} name */
    draw(now, listed, name) {
      [view, all, picked] = [now, listed, name];
      el("board").hidden = !view;
      fit();
      const home = el("boxes"), there = new Map(/** @type {HTMLElement[]} */ ([...home.children]).map((box) => [box.dataset.name, box]));
      view?.components.forEach(({ name: one, at }, i) => {
        if (!at) return;
        const box = there.get(one) ?? made(one);
        there.delete(one);
        put(box, at);
        box.style.zIndex = String(i + 1);
        box.toggleAttribute("data-picked", one === picked);
        if (!box.isConnected) home.append(box);
      });
      for (const box of there.values()) box.remove();
    },
  };
}
