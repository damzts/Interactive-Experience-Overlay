// @ts-check
// Every component there is, at the left. Pointing at one shows it, and a click adds it.
import { frame } from "./board.js";
import { grouped } from "./model.js";
import { make } from "./side.js";

/** @typedef {import("./model.js").Listed} Listed */
/** What fills the canvas is as large as that. */
const CANVAS = { width: 100, height: 100 };

/** @param {{ add: (one: Listed) => void, dress: (stage: import("./board.js").Stage) => void, layout: () => any }} say */
export function list(say) {
  const home = /** @type {HTMLElement} */ (document.getElementById("list")), search = /** @type {HTMLInputElement} */ (document.getElementById("search"));
  const look = /** @type {HTMLElement} */ (document.querySelector("#look > div")), about = /** @type {HTMLElement} */ (document.querySelector("#look > figcaption"));
  /** @type {Listed[]} */
  let all = [];
  /** @type {Set<string>} */
  let on = new Set();
  let seen = "";
  /** @type {ReturnType<typeof setTimeout> | undefined} */
  let soon;

  /** Only when the mouse rests on it. @param {Listed} one */
  function show(one) {
    clearTimeout(soon);
    if (seen === one.name) return;
    soon = setTimeout(() => {
      seen = one.name;
      const { width, height } = one.size ?? CANVAS, [wide, high] = [19.2 * width, 10.8 * height];
      const page = frame(look, `area=${one.name}`, (stage) => {
        say.dress(stage);
        stage.show(say.layout());
      });
      const scale = Math.min(look.clientWidth / wide, look.clientHeight / high);
      Object.assign(page.style, { width: `${wide}px`, height: `${high}px`, transform: `translate(-50%, -50%) scale(${scale})` });
      about.textContent = one.lacks.length ? `${one.name}. Needs ${one.lacks.map((table) => `[${table}]`).join(" or ")} in pulse.toml.` : one.name;
    }, 150);
  }

  function draw() {
    const groups = grouped(all, search.value).map(([name, some]) => {
      const items = some.map((one) => {
        const item = make("button", { onclick: () => say.add(one), title: on.has(one.name) ? "It is on this view" : "Add it" }, one.name);
        item.toggleAttribute("data-on", on.has(one.name));
        item.toggleAttribute("data-lacks", one.lacks.length > 0);
        item.addEventListener("pointerenter", () => show(one));
        item.addEventListener("pointerleave", () => clearTimeout(soon));
        item.addEventListener("focus", () => show(one));
        return item;
      });
      return make("section", {}, make("h3", {}, name), ...items);
    });
    home.replaceChildren(...(groups.length ? groups : [make("p", {}, "No component has that name.")]));
  }
  search.addEventListener("input", draw);

  return {
    /** @param {Listed[]} listed @param {string[]} names Those on this view. */
    draw(listed, names) {
      // A new list would take the focus away.
      if (listed === all && names.length === on.size && names.every((name) => on.has(name))) return;
      const focus = home.contains(document.activeElement) ? document.activeElement?.textContent : null;
      [all, on] = [listed, new Set(names)];
      draw();
      if (focus) [...home.querySelectorAll("button")].find((one) => one.textContent === focus)?.focus();
    },
  };
}
