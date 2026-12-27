// @ts-check
// The editor of the views. It has the state, and everything else shows it or changes it here.
import { board } from "./board.js";
import { list } from "./list.js";
import { add, history, inOne, inView, kept, move, remove, toEdit, wrongName } from "./model.js";
import { moments } from "./facts.js";
import { make, side } from "./side.js";
import { store } from "./store.js";

/** @typedef {import("./model.js").State} State */
/** @typedef {import("./model.js").Listed} Listed */
/** @typedef {import("../layout.js").View} View */

const el = (/** @type {string} */ id) => /** @type {any} */ (document.getElementById(id));
/** @type {State} */
let state = { theme: "plain", views: [] };
/** What there is besides: the components, the themes, the personas. @type {{ components: Listed[], themes: string[], cast: any[], looks: any }} */
let there = { components: [], themes: [], cast: [], looks: null };
let name = "", moment = "everything";
/** @type {string | null} */
let picked = null;
/** @type {import("./board.js").Stage | null} */
let stage = null;
const past = history();

const view = () => state.views.find((one) => one.name === name) ?? null;
/** For the page in the middle. @param {State} [now] */
const layout = (now = state) => ({ components: there.components, views: now.views });

/** @param {string} text @param {boolean} [isWrong] */
function status(text, isWrong = false) {
  el("status").textContent = text;
  el("status").toggleAttribute("data-wrong", isWrong);
}

/** Changes the state and saves it. Changes with the same `what` in a row are undone together. @param {State} next @param {string} [what] */
function change(next, what = "") {
  if (next === state) return;
  past.keep(state, what, performance.now());
  state = next;
  saver.save();
  draw();
}
/** @param {(view: View) => View} how @param {string} [what] */
const changeView = (how, what) => change(inView(state, name, how), what);

const saver = store({ state: () => toEdit(state), status, isBusy: () => middle.dragging, told(all, why) {
  state = { theme: all.theme, views: all.views };
  there = { components: all.components, themes: all.themes, cast: all.cast, looks: all.looks };
  past.forget();
  status(why);
  draw();
} });

const middle = board({
  pick(one) { picked = one; draw(); },
  preview: (one, at) => stage?.show(layout(inView(state, name, (now) => inOne(now, one, { at })))),
  place: (one, at) => changeView((now) => inOne(now, one, { at })),
});
/** @param {import("./board.js").Stage} page */
function dress(page) {
  page.dress(there.looks);
  page.wear(state.theme);
  page.play("everything", there.cast);
}
const left = list({ dress, layout, add(one) {
  if (!view()) return status("Make a view first.", true);
  picked = one.name;
  if (view()?.components.some((other) => other.name === one.name)) return draw();
  changeView((now) => add(now, one));
} });

/** The view that the page in the middle shows. */
let opened = "";
function draw() {
  if (!view()) name = state.views[0]?.name ?? "";
  if (!view()?.components.some((one) => one.name === picked)) picked = null;
  if (opened !== name) {
    [opened, stage] = [name, null];
    if (name) middle.open(name, (page) => { stage = page; page.dress(there.looks); page.wear(state.theme); page.show(layout()); page.play(moment, there.cast); });
  }
  stage?.wear(state.theme);
  stage?.show(layout());
  middle.draw(view(), there.components, picked);
  left.draw(there.components, view()?.components.map((one) => one.name) ?? []);
  side(el("side"), state, name, picked, there.components, right);
  options(el("view"), state.views.map((one) => one.name), name);
  options(el("theme"), there.themes, state.theme);
  el("undo").disabled = !past.can.undo;
  el("redo").disabled = !past.can.redo;
}
/** @param {HTMLSelectElement} select @param {string[]} all @param {string} now */
function options(select, all, now) {
  if ([...select.options].map((one) => one.value).join() !== all.join()) select.replaceChildren(...all.map((one) => make("option", { value: one }, one)));
  select.value = now;
}

/** @type {import("./side.js").Say} */
const right = {
  pick(one) { picked = one; draw(); },
  text: (one, text) => changeView((now) => inOne(now, one, { text }), `text ${one}`),
  move: (one, way) => changeView((now) => move(now, one, way)),
  remove: (one) => changeView((now) => remove(now, one)),
  copy(one, to) {
    const placed = view()?.components.find((other) => other.name === one);
    if (placed) change(inView(state, to, (now) => ({ ...now, components: [...remove(now, one).components, placed] })));
    status(`${one} is on ${to} too.`);
  },
  sound: (sound) => changeView((now) => ({ ...now, sound })),
  canvas: (canvas) => changeView((now) => ({ ...now, canvas })),
  number: (one, which, n) => changeView((now) => inOne(now, one, { at: kept({ .../** @type {any} */ (now.components.find((other) => other.name === one)?.at), [which]: n }) })),
  drop() { if (confirm(`Delete the view ${name}? Undo brings it back.`)) change({ ...state, views: state.views.filter((one) => one.name !== name) }); },
};

const step = (/** @type {"undo" | "redo"} */ which) => {
  const next = past[which](state);
  if (!next) return;
  state = next;
  saver.save();
  draw();
};
el("undo").onclick = () => step("undo");
el("redo").onclick = () => step("redo");
el("view").onchange = () => { [name, picked] = [el("view").value, null]; draw(); };
el("theme").onchange = () => change({ ...state, theme: el("theme").value });

/** The way of each arrow key. @type {Record<string, [number, number]>} */
const WAYS = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };
addEventListener("keydown", (e) => {
  const target = /** @type {HTMLElement} */ (e.target), key = e.key.toLowerCase();
  if (target.closest("input, select, dialog")) return;
  if ((e.ctrlKey || e.metaKey) && (key === "z" || key === "y")) {
    e.preventDefault();
    return step(key === "y" || e.shiftKey ? "redo" : "undo");
  }
  const now = view(), at = now?.components.find((one) => one.name === picked)?.at, way = WAYS[e.key];
  if (e.key === "Escape") return right.pick(null);
  if (!now || !picked) return;
  if (e.key === "Delete") return right.remove(picked);
  if (!way || !at) return;
  e.preventDefault();
  const one = picked, px = e.shiftKey ? 10 : 1;
  changeView((old) => inOne(old, one, { at: kept({ ...at, x: at.x + (100 * px * way[0]) / now.canvas[0], y: at.y + (100 * px * way[1]) / now.canvas[1] }) }), `move ${one}`);
});

const form = el("make").querySelector("form");
el("new").onclick = () => {
  form.reset();
  el("why").textContent = "";
  form.from.replaceChildren(make("option", { value: "" }, "Nothing"), ...state.views.map((one) => make("option", { value: one.name }, `A copy of ${one.name}`)));
  el("make").showModal();
};
form.addEventListener("submit", (/** @type {SubmitEvent} */ e) => {
  if (/** @type {HTMLButtonElement} */ (e.submitter)?.value !== "yes") return;
  // Not `form.name`, which is that of the form.
  const called = form.elements.namedItem("name").value, why = wrongName(state, called);
  el("why").textContent = why;
  if (why) return e.preventDefault();
  const components = state.views.find((one) => one.name === form.from.value)?.components ?? [];
  const canvas = /** @type {[number, number]} */ (form.shape.value.split("x").map(Number));
  [name, picked] = [called, null];
  change({ ...state, views: [...state.views, { name: called, canvas, sound: state.views.length === 0, components }] });
});

el("moments").append(...Object.keys(moments([])).map((one) => {
  const button = make("button", { onclick() { moment = one; stage?.play(one, there.cast); mark(); } }, one);
  button.dataset.moment = one;
  return button;
}));
function mark() { for (const one of el("moments").children) one.setAttribute("aria-pressed", String(one.dataset.moment === moment)); }
mark();

// It is only here, and is sent nowhere.
el("picture").onchange = async () => {
  const [file] = el("picture").files, back = el("back");
  if (!file) return;
  try {
    const picture = await createImageBitmap(file);
    [back.width, back.height] = [picture.width, picture.height];
    back.getContext("2d").drawImage(picture, 0, 0);
    el("clear").hidden = false;
  } catch {
    status("That is no picture.", true);
  }
};
el("clear").onclick = () => { [el("back").width, el("picture").value, el("clear").hidden] = [0, "", true]; };

saver.open().catch(() => status("Pulse does not answer. Load this page again when it runs.", true));
