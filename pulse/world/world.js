// @ts-check
// A page is a read-only node: it hears the stage and says nothing. Load it in OBS as a
// transparent browser source. `?area=chat` shows that area alone, so OBS can place it.
// `?who=&key=` uses a configured pass instead of a fetched one.

import { report, stir, voice, wake } from "./kit.js";
import { loudness } from "./loudness.js";
import { empty, expire, reduce } from "./reduce.js";
import { wires } from "./wires.js";

const query = new URLSearchParams(location.search);
/** The areas this page shows, by name. @type {Map<string, HTMLElement>} */
const areas = new Map();
for (const el of /** @type {NodeListOf<HTMLElement>} */ (document.querySelectorAll(".area"))) areas.set(el.id, el);
const only = query.get("area");
if (only) {
  if (!areas.has(only)) report(`no area ${only}: use ${[...areas.keys()].join(", ")}`);
  for (const [name, el] of areas) {
    if (name === only) el.classList.add("only");
    else areas.delete(name) && el.remove();
  }
}
// The look belongs to the whole page, also to one that shows a single area.
areas.set("page", document.body);
/** @type {Map<string, HTMLElement>} */
const shown = new Map();
/** What a file in `kinds/` has. With `LEAVE_MS` an element stays that long after its prop, to fade or fly off.
 * @typedef {{ default: (el: HTMLElement, props: any) => void, LEAVE_MS?: number }} Kind */
/** @type {Map<string, Kind | null>} */
const kinds = new Map();
/** What does not go at once, and the timer that ends it. @type {Map<string, ReturnType<typeof setTimeout>>} */
const fading = new Map();
let state = empty();
const look = wires();
/** Draws again when something ends that only the page knows of. @type {ReturnType<typeof setTimeout> | undefined} */
let ending;
let online = false;
let retry = 500;
/** Only one page may be heard: the one in OBS that shows her, or one opened with `?audio`. */
const audible = ("obsstudio" in window && areas.has("persona")) || query.has("audio");
/** @type {{ line: string, audio: HTMLAudioElement } | null} */
let playing = null;
/** The hub's world code when this page first asked. */
let build = "";

/** One file per kind in `kinds/`, loaded the first time it is needed. @param {string} kind */
function painter(kind) {
  if (!kinds.has(kind)) {
    kinds.set(kind, null);
    const load = /^[a-z]+$/.test(kind) ? import(`./kinds/${kind}.js`) : Promise.reject(new Error("bad name"));
    load.then(
      (module) => { kinds.set(kind, module); render(); },
      () => report(`no painter for prop kind ${kind}`),
    );
  }
  return kinds.get(kind)?.default;
}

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
  const seen = new Set(), now = performance.now();
  const { drawn, until } = look([...state.props.values()], now);
  clearTimeout(ending);
  if (until < Infinity) ending = setTimeout(render, until - now);
  drawn.forEach((prop, order) => {
    const area = areas.get(prop.area);
    const paint = area && painter(prop.kind);
    if (!paint) return;
    let el = shown.get(prop.id);
    // Back before it was gone.
    if (el && fading.has(prop.id)) stay(prop.id, el);
    if (el?.dataset.kind !== prop.kind) {
      if (el) become(el, prop.kind);
      el = document.createElement("div");
      el.className = `prop ${prop.kind}`;
      el.dataset.kind = prop.kind;
      el.dataset.id = prop.id;
      el.toggleAttribute("data-live", Boolean(prop.live));
      shown.set(prop.id, el);
    }
    if (el.parentElement !== area) area.append(el);
    // By style, not by moving nodes in the DOM, which would restart their animations.
    el.style.zIndex = el.style.order = String(order);
    try {
      paint(el, prop.props);
    } catch (e) {
      report(`cannot draw ${prop.kind} ${prop.id}: ${e}`);
      return;
    }
    seen.add(prop.id);
  });
  for (const [id, el] of shown) {
    if (seen.has(id) || fading.has(id)) continue;
    const ms = kinds.get(el.dataset.kind ?? "")?.LEAVE_MS;
    if (ms) leave(id, el, ms);
    else drop(id, el);
  }
  wake();
}

/** @param {string} id @param {HTMLElement} el */
function drop(id, el) {
  fading.delete(id);
  el.remove();
  shown.delete(id);
}

/** @param {string} id @param {HTMLElement} el @param {number} ms */
function leave(id, el, ms) {
  el.toggleAttribute("data-leaving", true);
  fading.set(id, setTimeout(() => { drop(id, el); wake(); }, ms));
}

/** The prop goes on as another kind. What it was leaves as its kind does, and may heed what it has become.
 * @param {HTMLElement} el @param {string} kind */
function become(el, kind) {
  const ms = kinds.get(el.dataset.kind ?? "")?.LEAVE_MS;
  if (!ms) return el.remove();
  el.dataset.leaving = kind;
  setTimeout(() => { el.remove(); wake(); }, ms);
}

/** @param {string} id @param {HTMLElement} el */
function stay(id, el) {
  clearTimeout(fading.get(id));
  fading.delete(id);
  el.removeAttribute("data-leaving");
}

async function credentials() {
  const key = query.get("key");
  if (key) return { who: query.get("who") ?? "world", key };
  return (await fetch("/world/pass", { cache: "no-store" })).json();
}

async function connect() {
  let pass;
  try {
    const { world, ...rest } = await credentials();
    // A different hub build: this page's modules are stale, so start over.
    if (build && world && world !== build) return location.reload();
    build ||= world ?? "";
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
