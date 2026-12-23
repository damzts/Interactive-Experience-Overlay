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
