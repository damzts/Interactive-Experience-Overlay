// @ts-check
// A face is a read-only node: it hears the stage and says nothing. Load it in OBS as a
// transparent browser source. `?who=&key=` uses a configured pass instead of a fetched one.

import { empty, expire, layers, reduce } from "./reduce.js";

const root = /** @type {HTMLElement} */ (document.getElementById("stage"));
const query = new URLSearchParams(location.search);
/** @type {Map<string, HTMLElement>} */
const shown = new Map();
/** @type {Map<string, ((el: HTMLElement, props: any) => void) | null>} */
const kinds = new Map();
let state = empty();
let online = false;
let retry = 500;
/** The hub's face code when this page first asked. */
let build = "";

/** One file per kind in `kinds/`, loaded the first time it is needed. @param {string} kind */
function painter(kind) {
  if (!kinds.has(kind)) {
    kinds.set(kind, null);
    const load = /^[a-z]+$/.test(kind) ? import(`./kinds/${kind}.js`) : Promise.reject(new Error("bad name"));
    load.then(
      (module) => { kinds.set(kind, module.default); render(); },
      () => console.warn(`no painter for prop kind ${kind}`),
    );
  }
  return kinds.get(kind);
}

/** Updates elements in place, keyed by id, so a fresh snapshot never flickers. */
function render() {
  const seen = new Set();
  layers(state).forEach((prop, order) => {
    const paint = painter(prop.kind);
    if (!paint) return;
    let el = shown.get(prop.id);
    if (el?.dataset.kind !== prop.kind) {
      el?.remove();
      el = document.createElement("div");
      el.className = `prop ${prop.kind}`;
      el.dataset.kind = prop.kind;
      root.append(el);
      shown.set(prop.id, el);
    }
    const p = /** @type {Record<string, any>} */ (prop.props);
    el.style.left = p.x === undefined ? "" : `${p.x}%`;
    el.style.top = p.y === undefined ? "" : `${p.y}%`;
    // Stacking by z-index: moving nodes in the DOM would restart their animations.
    el.style.zIndex = String(order);
    paint(el, p);
    seen.add(prop.id);
  });
  for (const [id, el] of shown) {
    if (!seen.has(id)) {
      el.remove();
      shown.delete(id);
    }
  }
}

async function credentials() {
  const key = query.get("key");
  if (key) return { who: query.get("who") ?? "face", key };
  return (await fetch("/face/pass", { cache: "no-store" })).json();
}

async function connect() {
  let pass;
  try {
    const { face, ...rest } = await credentials();
    // A different hub build: this page's modules are stale, so start over.
    if (build && face && face !== build) return location.reload();
    build ||= face ?? "";
    pass = rest;
  } catch {
    return later();
  }
  const ws = new WebSocket(`ws://${location.host}/ws`);
  ws.onopen = () => ws.send(JSON.stringify({ t: "join", v: 1, ...pass, hear: ["stage.**"], stage: true }));
  ws.onmessage = ({ data }) => {
    const frame = JSON.parse(data);
    if (frame.t === "ready") [online, retry] = [true, 500];
    if (frame.t === "nope") console.warn(`${frame.code}: ${frame.why}`);
    state = reduce(state, frame, Date.now());
    render();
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
  state = expire(state, Date.now());
  render();
}, 500);
connect();
