// @ts-check
// The page is a canvas. It hears the stage and says nothing, and each component draws what it wants of that. Load it in OBS as a
// transparent browser source. `?view=phone` is another view than the first. `?area=chat` shows that component alone, so OBS can place it.
// `?boxes` shows where each component is. The editor shows this page too, with `?try`, and then it hears no hub.

import { drawn } from "./drawn.js";
import { dress, from } from "./facts.js";
import { report, stir, voice, wake } from "./kit.js";
import { alone, styleOf, viewOf } from "./layout.js";
import * as effect from "./kinds/effect.js";
import * as theme from "./kinds/theme.js";
import { loudness } from "./loudness.js";
import { empty, expire, reduce } from "./reduce.js";

/** A file that draws. With `LEAVE_MS` an element stays that long after its prop, to fade or fly off.
 * @typedef {{ default: (el: HTMLElement, props: any) => void, LEAVE_MS?: number }} Kind */
/** On the canvas. `boxes` is where its props go, by the name of the part.
 * `draw` is what its look was made from, if that is a table.
 * @typedef {{ name: string, look: import("./facts.js").Look, kinds: Record<string, Kind>, boxes: Map<string | undefined, HTMLElement>, draw?: string }} Part */

const query = new URLSearchParams(location.search);
const only = query.get("area"), view = query.get("view");
document.documentElement.toggleAttribute("data-boxes", query.has("boxes"));

/** @param {string} name @param {import("./facts.js").Look} look @param {Record<string, Kind>} kinds @param {HTMLElement} el @returns {Part} */
const part = (name, look, kinds, el) => ({ name, look, kinds, boxes: new Map([[undefined, el]]) });

/** @param {string} name @param {string} [set] */
function box(name, set = "") {
  const el = document.createElement("div");
  el.id = name;
  el.className = `component ${set}`;
  document.body.append(el);
  return el;
}

/** What belongs to every page: the theme and the effects. @type {Part[]} */
const fixed = [part("theme", from({ theme: () => [{ kind: "theme" }] })(), { theme }, document.body)];
const sky = box("effects");
// Where no effect is seen, what it does to the air is felt all the same.
sky.hidden = Boolean(only) && only !== "effects";
fixed.push(part("effects", from({ effect: () => [{ kind: "effect" }] })(), { effect }, sky));
/** What is on this page, back to front. @type {Part[]} */
let parts = fixed;

/** The view of this page. @param {import("./layout.js").Layout} layout @returns {import("./layout.js").View | undefined} */
function wanted(layout) {
  if (only) {
    const one = layout.components.find(({ name }) => name === only);
    if (!one && only !== "effects") report(`no ${only} here. There are: effects, ${layout.components.map(({ name }) => name).join(", ")}`);
    return one && alone(one);
  }
  const found = viewOf(layout, view);
  if (!found) report(`no view ${view ?? ""} in world.toml. There are: ${layout.views.map(({ name }) => name).join(", ")}`);
  return found;
}

/** Puts what the hub says is on into the canvas. What was there already goes on, wherever it is now.
 * @param {import("./layout.js").Layout} layout */
export async function arrange(layout) {
  const placed = wanted(layout)?.components ?? [];
  const loaded = await Promise.all(placed.map(async (here) => {
    const one = layout.components.find(({ name }) => name === here.name);
    if (!one) return [];
    const there = parts.find(({ name }) => name === here.name), draw = one.draw && JSON.stringify(one.draw);
    if (there && there.draw !== draw) discard(there);
    const mine = there && there.draw === draw ? there : await load(one, draw);
    return mine ? [{ mine, style: styleOf(one, here, Boolean(only)) }] : [];
  }));
  const next = loaded.flat();
  for (const one of parts) if (!fixed.includes(one) && !next.some(({ mine }) => mine === one)) discard(one);
  next.forEach(({ mine, style }, i) => {
    const el = /** @type {HTMLElement} */ (mine.boxes.get(undefined));
    for (const [name, value] of Object.entries({ ...style, "z-index": String(i + 1) })) el.style.setProperty(name, value);
  });
  parts = [...fixed, ...next.map(({ mine }) => mine)];
}

/** @param {import("./layout.js").Listed} one @param {string} [draw] @returns {Promise<Part | undefined>} */
async function load({ name, set, draw: table }, draw) {
  const el = box(name, set);
  try {
    if (table) {
      el.classList.add("drawn");
      const { look, kinds } = drawn(table);
      return { ...part(name, look, kinds, el), draw };
    }
    const [made] = await Promise.all([import(`./components/${name}/${name}.js`), set && sheet(`/sets/${set}/${set}.css`), sheet(`/components/${name}/${name}.css`)]);
    const one = part(name, made.default(), made.kinds, el);
    for (const inner of made.parts ?? []) {
      const home = document.createElement("div");
      home.className = inner;
      el.append(home);
      one.boxes.set(inner, home);
    }
    return one;
  } catch (e) {
    el.remove();
    report(`cannot load the component ${name}: ${e}`);
  }
}

/** It is on this view no more. @param {Part} one */
function discard(one) {
  for (const [key, { el }] of shown) if (key.startsWith(`${one.name}/`)) drop(key, el);
  one.boxes.get(undefined)?.remove();
}

/** Before anything is drawn, so that nothing jumps. It stays, for when the component comes back. @param {string} href @returns {Promise<void>} */
const sheet = (href) => new Promise((done, failed) => {
  if (document.querySelector(`link[href="${href}"]`)) return done();
  const link = document.createElement("link");
  Object.assign(link, { rel: "stylesheet", href, onload: () => done(), onerror: () => failed(new Error(`no ${href}`)) });
  document.head.append(link);
});

/** By the name of the component and the id. @type {Map<string, { el: HTMLElement, kinds: Record<string, Kind> }>} */
const shown = new Map();
/** What does not go at once, and the timer that ends it. @type {Map<string, ReturnType<typeof setTimeout>>} */
const fading = new Map();
let state = empty();
/** Draws again when something ends that only the page knows of. @type {ReturnType<typeof setTimeout> | undefined} */
let ending;
let online = false;
let retry = 500;
/** Only one page may be heard: that of the view with sound, or of her alone, in OBS. Or one opened with `?audio`. */
let audible = false;
/** @type {{ line: string, audio: HTMLAudioElement } | null} */
let playing = null;
/** The hub's world code when this page first asked, the layout that it shows, and the last that it looked for. One is laid out after the
 * other, so that nothing is loaded twice. */
let build = "", laid = "", asked = "", laying = Promise.resolve();

/** Plays or stops a line. Cues are live only, so there is nothing to restore.
 * @param {string} topic @param {any} body */
function cue(topic, body) {
  if (topic === "cue.stop" && playing?.line !== body.line_id) return;
  playing?.audio.pause();
  playing = voice.loud = null;
  if (topic !== "cue.audio" || !String(body.url).startsWith("/cue/")) return;
  const now = (playing = { line: body.line_id, audio: new Audio(body.url) });
  now.audio.volume = body.volume;
  now.audio.play().catch((e) => report(`cannot play: ${e.message}`));
  voice.sounds = true;
  loudness(body.url).then((loud) => {
    if (playing !== now) return;
    voice.loud = () => (now.audio.ended ? null : loud(now.audio.currentTime));
    wake();
  }, (e) => report(`cannot measure a clip: ${e.message}`));
}

/** Updates elements in place, keyed by id, so a fresh snapshot never flickers. */
function render() {
  const seen = new Set(), now = performance.now(), facts = [...state.props.values()];
  let until = Infinity;
  for (const one of parts) {
    try {
      const looks = one.look(facts, now);
      until = Math.min(until, looks.until);
      looks.drawn.forEach((prop, order) => draw(one, prop, order) && seen.add(`${one.name}/${prop.id}`));
    } catch (e) {
      report(`the component ${one.name} failed: ${e}`);
    }
  }
  clearTimeout(ending);
  if (until < Infinity) ending = setTimeout(render, until - now);
  for (const [key, { el, kinds }] of shown) {
    if (seen.has(key) || fading.has(key)) continue;
    const ms = kinds[el.dataset.kind ?? ""]?.LEAVE_MS;
    if (ms) leave(key, el, ms);
    else drop(key, el);
  }
  wake();
}

/** True if it is there. @param {Part} part @param {import("./facts.js").Drawn} prop @param {number} order */
function draw({ name, kinds, boxes }, prop, order) {
  const key = `${name}/${prop.id}`, home = boxes.get(prop.part);
  if (!home || !kinds[prop.kind]) return report(`${name} has no ${prop.kind} or no ${prop.part}`);
  let el = shown.get(key)?.el;
  // Back before it was gone.
  if (el && fading.has(key)) stay(key, el);
  if (el?.dataset.kind !== prop.kind) {
    if (el) become(el, prop.kind, kinds);
    el = document.createElement("div");
    el.className = `prop ${prop.kind}`;
    el.dataset.kind = prop.kind;
    el.dataset.id = prop.id;
    el.toggleAttribute("data-live", Boolean(prop.live));
    shown.set(key, { el, kinds });
  }
  if (el.parentElement !== home) home.append(el);
  // By style, not by moving nodes in the DOM, which would restart their animations.
  el.style.zIndex = el.style.order = String(order);
  try {
    kinds[prop.kind].default(el, prop.props);
    return true;
  } catch (e) {
    return report(`cannot draw ${prop.kind} ${key}: ${e}`);
  }
}

/** @param {string} key @param {HTMLElement} el */
function drop(key, el) {
  clearTimeout(fading.get(key));
  fading.delete(key);
  el.remove();
  shown.delete(key);
}

/** @param {string} key @param {HTMLElement} el @param {number} ms */
function leave(key, el, ms) {
  el.toggleAttribute("data-leaving", true);
  fading.set(key, setTimeout(() => { drop(key, el); wake(); }, ms));
}

/** The prop goes on as another kind. What it was leaves as its kind does, and may heed what it has become.
 * @param {HTMLElement} el @param {string} kind @param {Record<string, Kind>} kinds */
function become(el, kind, kinds) {
  const ms = kinds[el.dataset.kind ?? ""]?.LEAVE_MS;
  if (!ms) return el.remove();
  el.dataset.leaving = kind;
  setTimeout(() => { el.remove(); wake(); }, ms);
}

/** @param {string} key @param {HTMLElement} el */
function stay(key, el) {
  clearTimeout(fading.get(key));
  fading.delete(key);
  el.removeAttribute("data-leaving");
}

/** Shows another layout, if it is one. @param {import("./layout.js").Layout} layout */
function lay(layout) {
  if (layout.build === laid) return laying;
  laid = layout.build;
  return (laying = laying.then(() => arrange(layout)).then(render));
}

/** What the hub says is on stage, or what the editor made up. @param {any} frame */
export function hear(frame) {
  state = reduce(state, frame, Date.now());
  render();
  stir();
}

async function connect() {
  let pass;
  try {
    const { world, layout, looks, effects, ...rest } = await (await fetch("/world/pass", { cache: "no-store" })).json();
    // A different hub build: this page's modules are stale, so start over.
    if (build && world !== build) return location.reload();
    dress(looks);
    effect.know(effects);
    await lay(layout);
    audible = query.has("audio") || ("obsstudio" in window && Boolean(wanted(layout)?.sound));
    build = world;
    pass = rest;
  } catch {
    return later();
  }
  const ws = new WebSocket(`ws://${location.host}/ws`);
  ws.onopen = () => ws.send(JSON.stringify({ t: "join", v: 1, ...pass, hear: audible ? ["stage.**", "cue.**"] : ["stage.**"], stage: true }));
  ws.onmessage = ({ data }) => {
    const frame = JSON.parse(data);
    if (frame.t === "ready") [online, retry] = [true, 500];
    if (frame.t === "nope") report(`${frame.code}: ${frame.why}`);
    if (frame.t === "signal" && frame.topic.startsWith("cue.")) return cue(frame.topic, frame.body);
    hear(frame);
    const told = String(state.props.get("layout")?.props.build ?? "");
    if (told && told !== laid && told !== asked) again(ws, told);
  };
  ws.onclose = () => {
    online = false;
    later();
  };
}

/** The owner changed the views. @param {WebSocket} ws @param {string} told */
async function again(ws, told) {
  asked = told;
  try {
    const layout = await (await fetch("/world/layout", { cache: "no-store" })).json(), sounds = Boolean(wanted(layout)?.sound);
    await lay(layout);
    // What a page hears it says when it joins.
    if ("obsstudio" in window && !query.has("audio") && sounds !== audible) ws.close();
  } catch (e) {
    report(`cannot read the views: ${e}`);
  }
}

function later() {
  setTimeout(connect, retry);
  retry = Math.min(retry * 2, 5000);
}

setInterval(() => {
  if (online) return;
  const left = expire(state, Date.now());
  if (left === state) return;
  state = left;
  render();
}, 500);
addEventListener("resize", wake);
if (!query.has("try")) connect();
