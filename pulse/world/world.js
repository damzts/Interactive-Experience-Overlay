// @ts-check
// The page is a canvas. It hears the stage and says nothing, and each component draws what it wants of that. Load it in OBS as a
// transparent browser source. `?area=chat` shows that component alone, so OBS can place it.
// `?boxes` shows where each component is. `?who=&key=` uses a configured pass instead of a fetched one.

import { drawn } from "./drawn.js";
import { dress, from } from "./facts.js";
import { report, stir, voice, wake } from "./kit.js";
import * as effect from "./kinds/effect.js";
import * as theme from "./kinds/theme.js";
import { loudness } from "./loudness.js";
import { empty, expire, reduce } from "./reduce.js";

/** A file that draws. With `LEAVE_MS` an element stays that long after its prop, to fade or fly off.
 * @typedef {{ default: (el: HTMLElement, props: any) => void, LEAVE_MS?: number }} Kind */
/** On the canvas. `boxes` is where its props go, by the name of the part.
 * @typedef {{ name: string, look: import("./facts.js").Look, kinds: Record<string, Kind>, boxes: Map<string | undefined, HTMLElement> }} Part */

const query = new URLSearchParams(location.search);
const only = query.get("area");
document.documentElement.toggleAttribute("data-boxes", query.has("boxes"));
/** The unit of all sizes, of a box that has this much of the height of the canvas. @param {number} height */
const unit = (height) => `calc(100vh / ${height})`;

/** @param {string} name @param {import("./facts.js").Look} look @param {Record<string, Kind>} kinds @param {HTMLElement} el @returns {Part} */
const part = (name, look, kinds, el) => ({ name, look, kinds, boxes: new Map([[undefined, el]]) });

/** @param {string} name */
function box(name) {
  const el = document.createElement("div");
  el.id = name;
  el.className = "component";
  document.body.append(el);
  return el;
}

/** What is on this page, back to front. The theme belongs to every page. @type {Part[]} */
const parts = [part("theme", from({ theme: () => [{ kind: "theme" }] })(), { theme }, document.body)];
const sky = box("effects");
// Where no effect is seen, what it does to the air is felt all the same.
sky.hidden = Boolean(only) && only !== "effects";
parts.push(part("effects", from({ effect: () => [{ kind: "effect" }] })(), { effect }, sky));

/** Puts what the hub says is on into the canvas.
 * @param {{ name: string, height: number, position: Record<string, number> | null, on: boolean, draw?: Record<string, any> }[]} components */
async function fill(components) {
  const names = ["effects", ...components.map(({ name }) => name)];
  if (only && !names.includes(only)) report(`no ${only} here. It is misspelled, or its table in world.toml is off. There are: ${names.join(", ")}`);
  const mine = components.filter(({ name, on }) => (only ? name === only : on));
  const boxes = mine.map(({ name, height, position }) => {
    const el = box(name);
    if (only) el.style.setProperty("--u", unit(height));
    else if (position) Object.assign(el.style, Object.fromEntries(["x", "y", "width", "height"].map((side) => [{ x: "left", y: "top" }[side] ?? side, `${position[side]}%`])));
    return el;
  });
  const loaded = await Promise.all(mine.map(async ({ name, draw }, i) => {
    try {
      if (draw) {
        boxes[i].classList.add("drawn");
        const { look, kinds } = drawn(draw);
        return [part(name, look, kinds, boxes[i])];
      }
      const [made] = await Promise.all([import(`./components/${name}/${name}.js`), sheet(`/components/${name}/${name}.css`)]);
      const one = part(name, made.default(), made.kinds, boxes[i]);
      for (const inner of made.parts ?? []) {
        const el = document.createElement("div");
        el.className = inner;
        boxes[i].append(el);
        one.boxes.set(inner, el);
      }
      return [one];
    } catch (e) {
      report(`cannot load the component ${name}: ${e}`);
      return [];
    }
  }));
  parts.push(...loaded.flat());
}

/** Before anything is drawn, so that nothing jumps. @param {string} href @returns {Promise<void>} */
const sheet = (href) => new Promise((done, failed) => {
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
/** Only one page may be heard: the one in OBS with everything or with her, or one opened with `?audio`. */
const audible = ("obsstudio" in window && (!only || only === "persona")) || query.has("audio");
/** @type {{ line: string, audio: HTMLAudioElement } | null} */
let playing = null;
/** The hub's world code when this page first asked. */
let build = "";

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

async function credentials() {
  const pass = await (await fetch("/world/pass", { cache: "no-store" })).json(), key = query.get("key");
  return key ? { ...pass, who: query.get("who") ?? "world", key } : pass;
}

async function connect() {
  let pass;
  try {
    const { world, components, looks, effects, ...rest } = await credentials();
    // A different hub build: this page's modules are stale, so start over.
    if (build && world !== build) return location.reload();
    if (!build) {
      dress(looks);
      effect.know(effects);
      await fill(components);
    }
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
    state = reduce(state, frame, Date.now());
    render();
    stir();
  };
  ws.onclose = () => {
    online = false;
    later();
  };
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
connect();
