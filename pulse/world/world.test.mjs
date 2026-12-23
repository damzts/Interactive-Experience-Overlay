import assert from "node:assert/strict";
import { readFileSync, readdirSync, statSync } from "node:fs";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { empty, expire, layers, reduce } from "./reduce.js";

const golden = JSON.parse(readFileSync(new URL("../fixtures/frames.json", import.meta.url)));
const [ready, reset, stage, put, merge, remove, clear] = golden.down;
const play = (frames, now = 1000) => frames.reduce((state, frame) => reduce(state, frame, now), empty());
const ids = (state) => layers(state).map((p) => p.id);
const prop = (state, id) => state.props.get(id);

test("a snapshot becomes the picture, bottom to top", () => {
  assert.deepEqual(ids(play([ready, stage])), ["back", "front"]);
});

test("a put adds above its z, merges, and null unsets", () => {
  const state = play([ready, stage, put, merge]);
  assert.deepEqual(ids(state), ["back", "new", "front"]);
  assert.deepEqual(prop(state, "back").props, { text: "under", y: 2 });
  assert.equal(prop(state, "back").expires_at, 9000, "a put without ttl keeps the deadline");
  assert.equal(prop(state, "new").expires_at, 1500);
});

test("a prop keeps its area until told otherwise, and starts in the sky", () => {
  const state = play([ready, stage, put, merge]);
  assert.deepEqual(["back", "new", "front"].map((id) => prop(state, id).area), ["sky", "chat", "caption"]);
  const signal = (body) => ({ t: "signal", topic: "stage.put", body });
  const moved = play([stage, signal({ id: "back", kind: "text", area: "chat" }), signal({ id: "mine", kind: "text" })]);
  assert.deepEqual([prop(moved, "back").area, prop(moved, "mine").area], ["chat", "sky"]);
});

test("remove and clear take exactly what they name", () => {
  assert.deepEqual(ids(play([ready, stage, put, remove])), ["back", "front"]);
  assert.deepEqual(ids(play([ready, stage, clear])), ["back"]);
});

test("a reset keeps the picture until the next snapshot replaces it", () => {
  const before = play([ready, stage, put]);
  assert.deepEqual(ids(reduce(before, reset, 0)), ["back", "new", "front"]);
  assert.deepEqual(ids(reduce(before, { t: "stage", n: 9, props: [] }, 0)), []);
});

test("reduce never changes the state it was given", () => {
  const before = play([ready, stage]);
  const snapshot = structuredClone(before);
  for (const frame of [put, merge, remove, clear]) reduce(before, frame, 0);
  assert.deepEqual(before, snapshot);
});

test("with no hub, props still leave when their time is up", () => {
  const state = play([ready, stage, put]);
  assert.deepEqual(ids(expire(state, 1499)), ["back", "new", "front"]);
  assert.deepEqual(ids(expire(state, 9000)), ["front"]);
});

test("frames the page has no use for change nothing", () => {
  const before = play([ready, stage]);
  for (const frame of golden.down.slice(7, 9)) assert.equal(reduce(before, frame, 0), before);
});

test("the core of the page stays within 1,000 lines, and each kind and effect within 150", () => {
  const root = fileURLToPath(new URL(".", import.meta.url));
  const files = readdirSync(root, { recursive: true })
    .map((name) => String(name).replaceAll("\\", "/"))
    .filter((name) => !name.endsWith(".test.mjs") && statSync(root + name).isFile());
  const lines = (name) => readFileSync(root + name, "utf8").split("\n").length;
  const small = (name) => /^(kinds|effects)\/.*js$/.test(name);
  const [own, core] = [files.filter(small), files.filter((name) => !small(name))];
  const all = core.reduce((sum, name) => sum + lines(name), 0);
  assert.ok(own.length && all <= 1000, `${all} lines`);
  for (const name of own) assert.ok(lines(name) <= 150, `${name} has ${lines(name)} lines`);
});

/** The browser's frames, called by hand, and an element that keeps what is drawn on it. */
function browser(t) {
  const frames = [];
  const [before, now] = [globalThis.requestAnimationFrame, { ms: performance.now() }];
  Object.assign(globalThis, { innerWidth: 1920, innerHeight: 1080, requestAnimationFrame: (f) => frames.push(f) });
  t.after(() => { globalThis.requestAnimationFrame = before; });
  const drawn = () => ({ setAttribute(name, value) { this[name] = value; } });
  const el = () => {
    const paths = Array.from({ length: 4 }, drawn);
    return { isConnected: true, dataset: {}, style: {}, firstChild: null, innerHTML: "", paths, querySelectorAll: () => paths };
  };
  const run = (most = 2000) => { for (let i = 0; i < most; i++) { const f = frames.shift(); if (!f) return i; f((now.ms += 16)); } return Infinity; };
  return { el, run };
}

test("the line swings when it is touched, comes to rest, and then draws no frame", async (t) => {
  const { el, run } = browser(t);
  const [{ default: line }, { place, wake }] = await Promise.all([import("./kinds/line.js"), import("./kit.js")]);
  const [wire, sitter] = [el(), el()];
  line(wire);
  assert.ok(run() <= 2, "nothing touched it");
  const { at, seat, hold, touch } = place("line");
  // Close to an end that is held, a bird shakes the line as much as anywhere, but hardly pulls it down.
  const first = 8.5;
  assert.ok(seat(sitter) >= first);
  const before = at(first)[1];
  touch(first, 26);
  wake();
  let shake = 0;
  while (run(1)) shake = Math.max(shake, Math.abs(at(first)[1] - before));
  assert.ok(shake > 0.2, `a landing is seen at the first seat, by ${shake}`);
  const [x, still] = at(90);
  hold(sitter, x, 48);
  touch(x, 26);
  wake();
  const frames = run();
  assert.ok(frames > 30 && frames < 600, `${frames} frames`);
  assert.ok(at(x)[1] > still + 0.05, "it bears the weight");
  assert.doesNotMatch(wire.paths[2].d, /NaN|undefined/);
  sitter.isConnected = false;
  wake();
  run();
  assert.ok(Math.abs(at(x)[1] - still) < 0.1, "and springs back");
  wire.isConnected = false;
  assert.equal(place("line"), undefined, "a place is gone with its prop");
});

test("what hangs from the line never covers what hung there before, and rises when that goes", async (t) => {
  const { el, run } = browser(t);
  // Two lines of chat, in pixels: one where the second thing hangs, and one below it.
  const chat = [320, 700].map((top) => ({ under: false, getBoundingClientRect: () => ({ left: 700, right: 1200, top }), toggleAttribute(_, on) { this.under = on; } }));
  Object.assign(globalThis, {
    ResizeObserver: class { observe() {} },
    document: { querySelectorAll: () => chat, createElementNS: () => ({ setAttribute() {}, children: [el(), el()].map((cord) => Object.assign(cord, { setAttribute() {} })) }) },
  });
  t.after(() => { delete globalThis.ResizeObserver; delete globalThis.document; });
  const [{ default: line }, { wake }, { hang }] = await Promise.all([import("./kinds/line.js"), import("./kit.js"), import("./hang.js")]);
  const wire = el();
  line(wire);
  const box = () => {
    const known = new Set();
    return Object.assign(el(), { offsetHeight: 108, append() {}, toggleAttribute() {}, setAttribute: (name) => known.add(name), hasAttribute: (name) => known.has(name), removeAttribute: (name) => known.delete(name) });
  };
  const way = { on: "line", cord: 3, weight: () => 300, spot: () => ({ x: 100, w: 40 }) };
  const [first, second, beside] = [box(), box(), box()];
  const [a, b, c] = [hang(first, way, true), hang(second, way, true), hang(beside, { ...way, spot: () => ({ x: 50, w: 40 }) }, true)];
  assert.ok(run() < Infinity, "they come to rest");
  assert.ok(b.at(0)[1] >= a.at(0)[1] + 10 + 3 - 0.1, "the second hangs below the first");
  assert.ok(c.at(0)[1] < a.at(0)[1] + 10, "and the third beside them");
  await null;
  assert.deepEqual(chat.map((one) => one.under), [true, false], "chat gives way only where something hangs");
  first.dataset.leaving = "";
  wake();
  run();
  await null;
  assert.ok(!chat[0].under, "and comes back");
  assert.ok(Math.abs(b.at(0)[1] - c.at(0)[1]) < 3, "it has the place to itself");
  wire.isConnected = false;
  wake();
  assert.ok(run() < 5 && !second.hasAttribute("data-hung"), "without the line it is where world.css puts it");
});

test("the signs of a vote stay on the line and do not touch, on every canvas", async () => {
  const [{ spot }, { NEWS }] = await Promise.all([import("./kinds/sign.js"), import("./hang.js")]);
  for (const to of [30, 41, 80, 118, 163, 220]) {
    for (let of = 2; of <= 9; of++) {
      const signs = Array.from({ length: of + 1 }, (_, at) => spot(at, of, 2, to));
      for (const [i, { x, w }] of signs.entries()) {
        assert.ok(w >= 12 && x - w / 2 >= 1.9 && x + w / 2 <= to + 0.1, `${i} of ${of} up to ${to}: ${x} ${w}`);
        const apart = signs.slice(i + 1).every((other) => Math.abs(other.x - x) > (other.w + w) / 2 || Math.abs(other.x - x) < 0.1 || i === 0);
        assert.ok(apart, `${i} of ${of} up to ${to}`);
      }
      if (to === 163 && of <= 4) assert.ok(signs.every(({ x, w }) => x + w / 2 < to - NEWS), "clear of the news");
    }
  }
});

test("the needle turns with every dollar and stays on the dial", async () => {
  const { angle } = await import("./kinds/meter.js");
  const turns = [0, 0.005, 0.01, 0.1, 1, 10, 500].map((usd) => Math.round(angle(usd)));
  assert.deepEqual(turns, [-115, -115, -115, -38, 38, 115, 115]);
});

test("a flock sits closer, and is told when there is no room", async (t) => {
  const { el } = browser(t);
  const [{ default: line }, { place }] = await Promise.all([import("./kinds/line.js"), import("./kit.js")]);
  const wire = el();
  line(wire);
  const { seat } = place("line");
  const seats = Array.from({ length: 99 }, () => seat(el(), true));
  const sat = seats.filter((x) => x !== null).sort((a, b) => a - b);
  assert.ok(sat.length > 30 && sat.length < 99, `${sat.length} sit`);
  assert.ok(sat.every((x, i) => !i || x - sat[i - 1] > 1.4), "nobody sits on another");
  assert.notEqual(seat(el()), null, "a message always finds a seat");
  wire.isConnected = false;
});

test("a voice is as loud as its clip, or as its letters", async () => {
  const { pieces } = await import("./loudness.js");
  const clip = Float32Array.from({ length: 1600 }, (_, i) => (i < 640 ? 0 : i < 1280 ? 0.5 : 0.25) * (i % 2 ? 1 : -1));
  assert.deepEqual(pieces(clip, 16000), [0, 1, 0.5]);
  assert.deepEqual(pieces(new Float32Array(700), 16000), [0, 0], "silence");
  const { guess } = await import("./kinds/caption.js");
  const at = [0, 260, 320, 380, 440].map((ms) => guess("sí a", ms));
  assert.deepEqual(at, [0, 0.5, 1, 0.1, 1]);
  assert.equal(guess("sí a", 600), null, "and then it is over");
});

const effects = readdirSync(new URL("./effects/", import.meta.url));

test("an effect knows kit.js and no other file, so that none depends on another", () => {
  for (const file of effects) {
    const code = readFileSync(new URL(`./effects/${file}`, import.meta.url), "utf8");
    const files = [...code.matchAll(/\b(?:from|import)\s*\(?\s*["'`]([^"'`]+)/g)].map((m) => m[1]);
    assert.deepEqual(files.filter((name) => name !== "../kit.js" && name !== "../kinds/effect.js"), [], file);
  }
});

for (const file of effects) {
  test(`${file} leaves everything as it was`, async (t) => {
    const { SKY, default: effect } = await import(`./effects/${file}`);
    const { air } = await import("./kit.js");
    const areas = new Map();
    const area = (id) => areas.get(id) ?? areas.set(id, { style: {} }).get(id);
    Object.assign(globalThis, { innerWidth: 1920, innerHeight: 1080, document: { getElementById: area } });
    t.after(() => { delete globalThis.document; });
    const drawn = () => ({ setAttribute(name, value) { assert.doesNotMatch(String(value), /NaN|undefined/, `${name} of ${file}`); } });
    const own = Array.from({ length: 30 }, drawn);
    const draw = effect({ isConnected: true, dataset: {}, style: {}, insertAdjacentHTML() {}, querySelector: drawn, querySelectorAll: () => own });
    if (SKY) assert.match(SKY, /gradient/);
    const full = { strength: 1, low: 1, burst: 1, dt: 0.016 };
    for (const front of [190, 90, -20, null]) draw({ ...full, front, now: 1000 + (front ?? 0) });
    assert.equal(draw({ strength: 0, low: 0.5, front: null, burst: 0, dt: 0.016, now: 2000 }), false, "it stands still when it is over");
    for (const [id, { style }] of areas) assert.deepEqual(Object.values(style).filter(Boolean), [], `${id} after ${file}`);
    assert.deepEqual(Object.values(air).filter(Boolean), []);
  });
}

test("a prop is live only if it came while the page was open", () => {
  const state = play([ready, stage, put, merge]);
  assert.deepEqual(["back", "new"].map((id) => prop(state, id).live), [undefined, true]);
});

test("the persona's caption and avatar layer above the wall", () => {
  const state = play([ready, stage, ...golden.down.slice(9)]);
  assert.deepEqual(ids(state), ["back", "front", "avatar", "caption"]);
  assert.deepEqual(prop(state, "caption").props, { text: "hello", tone: "attention" });
});

test("a theme sets every property of the look and nothing else", () => {
  const read = (name) => readFileSync(new URL(name, import.meta.url), "utf8").replace(/\/\*[^]*?\*\//g, "");
  const names = (css) => [...css.matchAll(/(--[a-z]+)\s*:/g)].map((m) => m[1]);
  const look = names(read("./world.css").match(/:root \{[^}]*\}/)[0]);
  for (const file of readdirSync(new URL("./themes/", import.meta.url))) {
    const css = read(`./themes/${file}`);
    assert.match(css, /^\s*:root \{[^{}]*\}\s*$/, file);
    assert.deepEqual(names(css), look, file);
    assert.doesNotMatch(css, /url\(|@import|https?:/, `${file} loads nothing`);
    assert.equal(css.split(";").filter((line) => /:\s*\S/.test(line)).length, look.length, `${file} has only properties`);
  }
});
