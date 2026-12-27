import assert from "node:assert/strict";
import { readFileSync, readdirSync, statSync } from "node:fs";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { drawn } from "./drawn.js";
import { empty, expire, reduce } from "./reduce.js";
import wires, { kinds as onWires, parts } from "./components/wires/wires.js";

const golden = JSON.parse(readFileSync(new URL("../fixtures/frames.json", import.meta.url)));
const [ready, reset, stage, put, merge, remove, clear] = golden.down;
const play = (frames, now = 1000) => frames.reduce((state, frame) => reduce(state, frame, now), empty());
const ids = (state) => [...state.props.keys()];
const prop = (state, id) => state.props.get(id);

test("a snapshot is what is true, in the order in which it came", () => {
  assert.deepEqual(ids(play([ready, stage])), ["old", "line"]);
});

test("a put comes last, merges, and null unsets", () => {
  const state = play([ready, stage, put, merge]);
  assert.deepEqual(ids(state), ["old", "line", "new"]);
  assert.deepEqual(prop(state, "old").props, { name: "V", text: "old", about: "m1" });
  assert.equal(prop(state, "old").expires_at, 9000, "a put without ttl keeps the deadline");
  assert.equal(prop(state, "new").expires_at, 1500);
});

test("remove and clear take exactly what they name", () => {
  assert.deepEqual(ids(play([ready, stage, put, remove])), ["old", "line"]);
  assert.deepEqual(ids(play([ready, stage, clear])), ["old"]);
});

test("a reset keeps the picture until the next snapshot replaces it", () => {
  const before = play([ready, stage, put]);
  assert.deepEqual(ids(reduce(before, reset, 0)), ["old", "line", "new"]);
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
  assert.deepEqual(ids(expire(state, 1499)), ["old", "line", "new"]);
  assert.deepEqual(ids(expire(state, 9000)), ["line"]);
});

test("frames the page has no use for change nothing", () => {
  const before = play([ready, stage]);
  for (const frame of golden.down.slice(7, 9)) assert.equal(reduce(before, frame, 0), before);
});

test("the core of the page stays within 1,000 lines, and each file of a component, set, kind, effect and the editor within 200", () => {
  const root = fileURLToPath(new URL(".", import.meta.url));
  const files = readdirSync(root, { recursive: true })
    .map((name) => String(name).replaceAll("\\", "/"))
    .filter((name) => !name.endsWith(".test.mjs") && statSync(root + name).isFile());
  const lines = (name) => readFileSync(root + name, "utf8").split("\n").length;
  const small = (name) => /^(components|sets|kinds|effects|edit)\/.*\.(js|css|toml|html)$/.test(name);
  const [own, core] = [files.filter(small), files.filter((name) => !small(name))];
  const all = core.reduce((sum, name) => sum + lines(name), 0);
  assert.ok(own.length && all <= 1000, `${all} lines`);
  for (const name of own) assert.ok(lines(name) <= 200, `${name} has ${lines(name)} lines`);
});

/** The browser's frames, called by hand, and an element that keeps what is drawn on it. */
function browser(t) {
  const frames = [];
  const [before, now] = [globalThis.requestAnimationFrame, { ms: performance.now() }];
  Object.assign(globalThis, { innerWidth: 1920, innerHeight: 1080, requestAnimationFrame: (f) => frames.push(f) });
  t.after(() => { globalThis.requestAnimationFrame = before; });
  const drawn = () => ({ setAttribute(name, value) { this[name] = value; } });
  const el = () => {
    const paths = Array.from({ length: 5 }, drawn);
    return { isConnected: true, dataset: {}, style: {}, firstChild: null, innerHTML: "", paths, querySelectorAll: () => paths };
  };
  const run = (most = 2000) => { for (let i = 0; i < most; i++) { const f = frames.shift(); if (!f) return i; f((now.ms += 16)); } return Infinity; };
  return { el, run, now };
}

test("the line swings when it is touched, comes to rest, and then draws no frame", async (t) => {
  const { el, run } = browser(t);
  const [{ default: line }, { place, wake }] = await Promise.all([import("./components/wires/line.js"), import("./kit.js")]);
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

/** A page that has only its air. `feel` brings an effect that is on until it leaves. */
async function weather(t) {
  const { el, run, now } = browser(t), said = {};
  t.mock.method(performance, "now", () => now.ms);
  globalThis.document = { createElement: el, documentElement: { style: { setProperty: (name, value) => { said[name] = value; } } } };
  t.after(() => { delete globalThis.document; });
  const [{ default: effect }, { air, animate, setAir, wake }] = await Promise.all([import("./kinds/effect.js"), import("./kit.js")]);
  const feel = async (name, seen = false) => {
    const one = Object.assign(el(), { drew: 0, dataset: { live: "" }, replaceChildren() {}, closest: () => (seen ? null : {}), querySelector: () => el(), insertAdjacentHTML() { one.drew++; } });
    effect(one, { effect: name });
    await import(`./effects/${name}.js`);
    await new Promise((done) => setTimeout(done));
    return one;
  };
  return { el, run, said, air, setAir, animate, wake, feel };
}

test("a page that does not show an effect has the same air, and draws only while that changes", async (t) => {
  const { el, run, said, air, animate, wake, feel } = await weather(t);
  let drawn = 0;
  animate(el(), () => { drawn = air("wind"); return false; });
  const wind = await feel("wind");
  run(28);
  assert.ok(air("wind") > 0.3 && air("wind") < 0.7, `half of it after half of the time, ${air("wind")}`);
  assert.ok(run() < 40, "and then no frame is drawn");
  assert.deepEqual([air("wind"), said["--air-wind"], air("wet"), wind.drew], [1, "1.000", 0, 0]);
  assert.equal(drawn, 1, "also for what moves before the effect does");
  wind.dataset.leaving = "";
  wake();
  assert.ok(run() < 60);
  assert.deepEqual([air("wind"), said["--air-wind"], drawn], [0, "", 0], "when it is over it is as if it had never been");
  wind.isConnected = false;
  wake();
  run();
  await feel("spark");
  assert.equal(run(), 0, "an effect that does nothing to the air is nothing here");
});

test("of several effects the strongest counts, and never for more than all of it", async (t) => {
  const { el, air, setAir } = await weather(t);
  const [a, b] = [el(), el()];
  setAir(a, { wet: 1, wind: 0.2 }, 0.5);
  assert.ok(setAir(b, { wind: 9 }, 1));
  assert.deepEqual([air("wet"), air("wind")], [0.5, 1]);
  assert.ok(!setAir(b, { wind: 9 }, 1), "that is no news");
  setAir(b, { wind: 9 }, 0);
  assert.equal(air("wind"), 0.1);
  setAir(b, { wind: "hard", wet: -1 }, 1);
  assert.deepEqual([air("wet"), air("wind"), setAir(b, { wind: "hard", wet: -1 }, 1)], [0.5, 0.1, false], "what is no number is nothing");
  setAir(b, {}, 0);
  setAir(a, { wet: 1, wind: 0.2 }, 0);
  assert.deepEqual([air("wet"), air("wind")], [0, 0]);
});

test("the line sways in the wind and drips in the wet, and is still again after it", async (t) => {
  const { el, run, setAir, wake } = await weather(t);
  const [{ default: line }, { place }] = await Promise.all([import("./components/wires/line.js"), import("./kit.js")]);
  const [wire, effect] = [el(), el()], drips = () => wire.paths[4].d;
  line(wire);
  run();
  const still = place("line").at(80)[1];
  const moves = (frames) => Array.from({ length: frames }, () => (run(1), Math.abs(place("line").at(80)[1] - still))).reduce((a, b) => Math.max(a, b));
  setAir(effect, { wind: 1 }, 1);
  wake();
  assert.ok(moves(300) > 0.2 && moves(300) < 1.2, "it is seen, and what hangs from it can be read");
  assert.ok(!drips(), "it is dry");
  setAir(effect, { wet: 1 }, 1);
  assert.ok(moves(600) < 1.2 && moves(60) < 0.05, "rain does not move it");
  assert.match(drips(), /^M[^NZ]+Z/);
  assert.doesNotMatch(drips(), /NaN|undefined/);
  setAir(effect, { wet: 1 }, 0);
  assert.ok(run() < 400, "no frame is drawn when it is over");
  assert.equal(drips(), "");
  assert.ok(Math.abs(place("line").at(80)[1] - still) < 0.02);
  wire.isConnected = false;
});

test("a message, the wind and the rain move the strip, and then it draws no frame", async (t) => {
  const { el, run, setAir, wake } = await weather(t);
  const [{ default: surface }, { default: beat }] = await Promise.all([import("./components/panel/surface.js"), import("./components/panel/beat.js")]);
  const path = { setAttribute(_, d) { this.d = d; } }, message = el();
  const strip = Object.assign(el(), { querySelector: () => path }), sky = el();
  const high = () => Math.max(...[...path.d.matchAll(/v([\d.]+)/g)].map(([, one]) => Number(one)));
  surface(strip);
  run();
  assert.ok(high() < 0.1);
  beat(message, { on: "strip", messages: 7 });
  assert.equal(run(), 0, "what came before the page was open is no news");
  beat(message, { on: "strip", messages: 8 });
  wake();
  run(6);
  assert.ok(high() > 1, `${high()}`);
  assert.ok(run() < 400 && high() < 0.1);
  for (const what of ["wind", "wet"]) {
    setAir(sky, { [what]: 1 }, 1);
    wake();
    assert.equal(run(200), Infinity, what);
    assert.ok(high() > 0.5 && high() < 14, `${what} ${high()}`);
    assert.doesNotMatch(path.d, /NaN/);
    setAir(sky, {}, 0);
    assert.ok(run() < 500, `${what} is over`);
  }
  strip.isConnected = false;
  wake();
  run();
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
  const [{ default: line }, { wake }, { hang }] = await Promise.all([import("./components/wires/line.js"), import("./kit.js"), import("./components/wires/hang.js")]);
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

test("an effect that is on hears of a new size and does not start over", async (t) => {
  const { el, run } = browser(t);
  const [{ default: effect }, { wake }] = await Promise.all([import("./kinds/effect.js"), import("./kit.js")]);
  globalThis.document = { createElement: () => ({ style: {} }) };
  t.after(() => { delete globalThis.document; });
  const lamps = Array.from({ length: 30 }, () => ({ setAttribute(name, value) { this[name] = value; } }));
  let made = 0;
  const own = Object.assign(el(), { replaceChildren() {}, closest: () => null, querySelector: () => ({ style: {} }), querySelectorAll: () => lamps, insertAdjacentHTML: () => { made++; } });
  const lit = () => lamps.filter(({ display }) => display === "").length;
  effect(own, { effect: "lanterns", size: 4 });
  await import("./effects/lanterns.js").then(() => new Promise(setImmediate));
  run(1000);
  assert.equal(lit(), 4);
  effect(own, { effect: "lanterns", size: 6 });
  wake();
  run(1000);
  assert.deepEqual([lit(), made], [6, 1]);
  own.isConnected = false;
  wake();
  run();
});

test("the signs of a vote stay on the line and do not touch, on every canvas", async () => {
  const [{ spot }, { NEWS }] = await Promise.all([import("./components/wires/sign.js"), import("./components/wires/hang.js")]);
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
  const { angle } = await import("./components/wires/meter.js");
  const turns = [0, 0.005, 0.01, 0.1, 1, 10, 500].map((usd) => Math.round(angle(usd)));
  assert.deepEqual(turns, [-115, -115, -115, -38, 38, 115, 115]);
});

test("a flock sits closer, and is told when there is no room", async (t) => {
  const { el } = browser(t);
  const [{ default: line }, { place }] = await Promise.all([import("./components/wires/line.js"), import("./kit.js")]);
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
  const { guess } = await import("./kinds/voice.js");
  const at = [0, 260, 320, 380, 440].map((ms) => guess("sí a", ms));
  assert.deepEqual(at, [0, 0.5, 1, 0.1, 1]);
  assert.equal(guess("sí a", 600), null, "and then it is over");
});

const effects = readdirSync(new URL("./effects/", import.meta.url));

test("an effect knows the width of the picture and nothing that is in it", () => {
  for (const file of effects) {
    const code = readFileSync(new URL(`./effects/${file}`, import.meta.url), "utf8");
    const files = [...code.matchAll(/\b(?:from|import)\s*\(?\s*["'`]([^"'`]+)/g)].map((m) => m[1]);
    assert.deepEqual(files.filter((name) => name !== "../kit.js" && name !== "../kinds/effect.js"), [], file);
    assert.deepEqual([...code.matchAll(/^import (.*) from/gm)].map((m) => m[1]), ["{ width }"], file);
    assert.doesNotMatch(code, /#[0-9a-f]{3,8}\b/i, `${file} takes its colours from the theme`);
    assert.doesNotMatch(code, /\b(document|globalThis|window|parentElement|closest)\b/, `${file} stays in its own element`);
  }
});

test("what an effect does to the air is something that a component heeds, and the other way round", async () => {
  const does = await Promise.all(effects.map(async (file) => Object.entries((await import(`./effects/${file}`)).AIR ?? {})));
  for (const [what, most] of does.flat()) assert.ok(/^[a-z]+$/.test(what) && most > 0 && most <= 1, what);
  const root = new URL("./components/", import.meta.url);
  const code = readdirSync(root, { recursive: true }).filter((name) => /\.(js|css)$/.test(name)).map((name) => readFileSync(new URL(String(name).replaceAll("\\", "/"), root), "utf8")).join("");
  const heeds = [...code.matchAll(/\bair\("([a-z]+)"\)|--air-([a-z]+)/g)].map(([, js, css]) => js ?? css);
  assert.deepEqual([...new Set(does.flat().map(([what]) => what))].sort(), [...new Set(heeds)].sort());
});

for (const file of effects) {
  test(`${file} draws on every frame and is over at the end`, async () => {
    const { SKY, default: effect } = await import(`./effects/${file}`);
    Object.assign(globalThis, { innerWidth: 1920, innerHeight: 1080 });
    const drawn = () => ({ setAttribute(name, value) { assert.doesNotMatch(String(value), /NaN|undefined/, `${name} of ${file}`); } });
    const own = Array.from({ length: 30 }, drawn);
    const draw = effect({ isConnected: true, dataset: {}, style: {}, insertAdjacentHTML() {}, querySelector: drawn, querySelectorAll: () => own });
    if (SKY) assert.match(SKY, /gradient/);
    const full = { strength: 1, low: 1, burst: 1, dt: 0.016 };
    for (const front of [190, 90, -20, null]) for (const size of [null, 0, 1, 5_000]) draw({ ...full, front, size, now: 1000 + (front ?? 0) });
    assert.equal(draw({ strength: 0, low: 0.5, front: null, burst: 0, size: 5_000, dt: 0.016, now: 2000 }), false, "it stands still when it is over");
  });
}

/** Plays an effect for some seconds, with `size` or what it says for each second, and gives what `look` sees in each frame. */
async function plays(name, seconds, size, look) {
  Object.assign(globalThis, { innerWidth: 1920, innerHeight: 1080 });
  const { default: effect } = await import(`./effects/${name}.js`);
  const found = {};
  const all = (selector) => (found[selector] ??= Array.from({ length: 30 }, () => ({ setAttribute(name, value) { this[name] = value; } })));
  const draw = effect({ insertAdjacentHTML() {}, querySelector: (selector) => all(selector)[0], querySelectorAll: all });
  return Array.from({ length: seconds * 50 }, (_, i) => {
    const goes = draw({ strength: 1, low: 1, front: null, burst: 0, size: typeof size === "function" ? size(i / 50) : size, dt: 0.02, now: i * 20 });
    return look(found, goes);
  });
}

test("one lantern lights up for each gift, more of them when more come, and none goes out", async () => {
  const lit = (found, goes) => [found.g.flatMap((one, i) => (one.display === "" ? [i] : [])), goes];
  const at = async (size) => (await plays("lanterns", 6, size, lit)).at(-1);
  const row = Array.from({ length: 18 }, (_, i) => i);
  assert.deepEqual(await at(null), [row, false], "the whole row, and then it is still");
  assert.deepEqual(await at(1), [[7, 8, 9], false], "a few at least, in the middle");
  assert.deepEqual((await at(7))[0], [5, 6, 7, 8, 9, 10, 11]);
  assert.deepEqual((await at(500))[0], row, "no more than there is room for");
  const more = await plays("lanterns", 6, (t) => (t < 3 ? 4 : 9), lit);
  assert.deepEqual([more[149][0].length, more[149][1], more[150][1], more.at(-1)[0].length], [4, false, true, 9]);
  const host = await plays("lanterns", 6, (t) => (t < 3 ? null : 2), lit);
  assert.deepEqual(host.at(-1)[0], row, "what is lit stays lit");
});

test("a bigger raid has more rockets, and they never open three times in a second", async () => {
  const opened = async (size) => {
    const seen = await plays("fireworks", 14, size, (found) => found.path.slice(0, 16).filter((_, i) => i % 2).map(({ d }) => (d?.match(/M/g) ?? []).length > 1));
    return seen.flatMap((now, i) => now.flatMap((open, rocket) => (open && !seen[i - 1]?.[rocket] ? [i / 50] : [])));
  };
  const [plain, one, some, many, most] = await Promise.all([null, 1, 20, 100, 90_000].map(opened));
  assert.deepEqual(plain, one);
  assert.ok(plain.length < some.length && some.length < many.length, `${plain.length} ${some.length} ${many.length}`);
  assert.deepEqual(many, most);
  assert.ok(most.every((at, i) => !i || at - most[i - 1] > 1 / 3), `${most}`);
});

test("one spark runs for each follower, a few at most, and one more for the next", async () => {
  const runs = async (size) => {
    const seen = await plays("spark", 6, size, (found, goes) => [found["svg > g"].map(({ opacity }) => Number(opacity ?? 0) > 0), goes]);
    assert.equal(seen.at(-1)[1], false, "and then it is over");
    return seen.reduce((sum, [now], i) => sum + now.filter((on, one) => on && !seen[i - 1]?.[0][one]).length, 0);
  };
  assert.deepEqual(await Promise.all([null, 1, 3, 40].map(runs)), [1, 1, 3, 5]);
  assert.equal(await runs((t) => (t < 1 ? 1 : 2)), 2);
});

/** Plays an effect made of pictures, and gives for each frame where those are that are on their way, and whether it goes on. */
async function flies(t, told, seconds, size = null, wind = 0) {
  const { el } = browser(t);
  const [{ default: pictures }, { setAir }] = await Promise.all([import("./kinds/pictures.js"), import("./kit.js")]);
  const on = new Set();
  const img = () => ({ style: {}, naturalWidth: 400, naturalHeight: 100, decode: async () => {}, cloneNode() { return Object.assign(img(), { src: this.src }); }, remove() { on.delete(this); } });
  globalThis.document = { createElement: img, documentElement: { style: { setProperty() {} } } };
  t.after(() => { delete globalThis.document; });
  const air = el();
  setAir(air, { wind: 1 }, wind);
  const draw = pictures({ pictures: ["a b/c.png", "d.png"], moves: "falls", seconds, long: false, ...told })({ append: (one) => on.add(one) });
  await new Promise(setImmediate);
  const seen = Array.from({ length: seconds * 50 }, (_, i) => {
    const goes = draw({ strength: 1, low: 1, front: null, burst: 0, size: typeof size === "function" ? size(i / 50) : size, dt: 0.02, now: i * 20 });
    return { goes, on: [...on].map((one) => ({ one, src: one.src, width: one.style.width, height: one.style.height, at: one.style.transform.match(/-?[\d.]+/g).map(Number) })) };
  });
  assert.equal(draw({ strength: 0, low: 1, front: null, burst: 0, size: 1, dt: 0.02, now: 0 }), false, "it stands still when it is over");
  setAir(air, {}, 0);
  return seen;
}
/** The first that came, as it was then. */
const firstOf = (seen) => seen.find(({ on }) => on.length).on[0];
const allOf = (seen) => new Set(seen.flatMap(({ on }) => on.map(({ one }) => one))).size;

test("the pictures of the owner fall, rise or cross, keep their shape, and are through at the end", async (t) => {
  const ways = { falls: [1, 1], rises: [1, -1], crosses: [0, -1] };
  for (const [moves, [axis, sign]] of Object.entries(ways)) {
    const seen = await flies(t, { moves }, 10);
    const { one, ...start } = firstOf(seen), way = seen.flatMap(({ on }) => on.filter((now) => now.one === one).map(({ at }) => at[axis]));
    assert.ok(sign * (way.at(-1) - way[0]) > 1000, `${moves} ${way[0]} ${way.at(-1)}`);
    assert.deepEqual([...new Set(seen.flatMap(({ on }) => on.map(({ src }) => src)))].sort(), ["/media/a%20b/c.png", "/media/d.png"]);
    const [w, h] = ["width", "height"].map((side) => Number(start[side].match(/[\d.]+/)[0]));
    assert.ok(Math.abs(w / h - 4) < 0.02, `${w} ${h}`);
    assert.deepEqual([seen.at(-1).on.length, seen.at(-1).goes], [0, false], moves);
  }
});

test("a bigger cause brings more pictures, up to a limit, and one more cause a few more", async (t) => {
  const [one, some, most] = [await flies(t, {}, 10, 1), await flies(t, {}, 10, 10), await flies(t, {}, 10, 90_000)].map(allOf);
  assert.ok(one < some && some < most && most <= 40, `${one} ${some} ${most}`);
  const more = await flies(t, {}, 20, (at) => (at < 1 ? 90_000 : 90_001));
  assert.equal(allOf(more), most + 3);
});

test("a long effect of pictures is a stream that goes on, with fewer of them at once", async (t) => {
  const seen = await flies(t, { long: true }, 60);
  const counts = seen.slice(1000).map(({ on }) => on.length);
  assert.ok(Math.min(...counts) >= 3 && Math.max(...counts) <= 14, `${Math.min(...counts)} ${Math.max(...counts)}`);
  assert.ok(seen.every(({ goes }) => goes));
});

test("the wind carries the pictures along", async (t) => {
  const drift = async (wind) => {
    const seen = await flies(t, {}, 10, 1, wind), { one, at } = firstOf(seen);
    return seen.flatMap(({ on }) => on.filter((now) => now.one === one)).at(-1).at[0] - at[0];
  };
  assert.ok((await drift(1)) < (await drift(0)) - 200);
});

test("a prop is live only if it came while the page was open", () => {
  const state = play([ready, stage, put, merge]);
  assert.deepEqual(["old", "new"].map((id) => prop(state, id).live), [undefined, true]);
});

/** A look at some facts, given by kind. */
const facts = (all) => Object.entries(all).map(([kind, props]) => ({ id: kind, kind, props, live: true }));
const shown = (look, all, now = 0) => new Map(look(facts(all), now).drawn.map((one) => [one.id, one]));
const answers = (...counts) => counts.map((count, i) => ({ call: `!${i + 1}`, text: "x", count, won: false }));

const names = readdirSync(new URL("./components/", import.meta.url));
const EXAMPLES = {
  message: { name: "V", text: "hi" }, crowd: { messages: 1 }, raid: { viewers: 2 }, vote: { state: "open", answers: answers(1, 0) },
  job: { state: "starting" }, work: { work: "reply", title: "x" }, usage: { cost: "$0.10", tokens: "2k" }, question: {}, speaker: { talking: true, src: "/media/a.png" },
  caption: { by: "persona" }, notice: {}, flow: { nodes: [] }, now: { text: "x" },
  chat: { viewers: 3 }, evening: { subs: 1, follows: 0, raids: 0, jobs: 0, votes: 0 }, cast: { personas: [{ id: "ene", name: "Ene", src: null }] },
};

/** The `draw` of a component that has no other file. It is on one line. */
function tableOf(name) {
  const draw = readFileSync(new URL(`./components/${name}/component.toml`, import.meta.url), "utf8").match(/^draw = (\{.*\})/m)?.[1];
  return draw && JSON.parse(draw.replace(/(\w+) = /g, '"$1": '));
}
const drawnBy = (table) => ({ default: () => drawn(table).look, kinds: drawn(table).kinds });
const schema = JSON.parse(readFileSync(new URL("../fixtures/schema.json", import.meta.url)));

test("a component that is only a table names values that its fact has", () => {
  for (const { text, value, lit, ...table } of names.map(tableOf).filter(Boolean)) {
    const has = Object.keys(schema.props[table.shows].properties);
    // With rows, these three are of a row.
    const its = table.rows ? table : { ...table, text, value, lit };
    for (const [, name] of JSON.stringify(its).matchAll(/\{(\w+)\}/g)) assert.ok(has.includes(name), `${table.shows} has no ${name}`);
  }
});

/** For a component that waits until something is over. */
const OVER = { moment: { vote: { state: "done", question: "x", answers: [{ text: "x", won: true }] }, job: { state: "done", who: "x" } } };

for (const name of names) {
  test(`${name} draws the facts that its component.toml names and no other, with what it has`, async () => {
    const file = (end) => readFileSync(new URL(`./components/${name}/${end}`, import.meta.url), "utf8");
    const table = tableOf(name);
    const named = table ? [table.shows] : file("component.toml").match(/^shows = \[(.*)\]/m)[1].match(/\w+/g);
    const { default: make, kinds, parts = [undefined] } = table ? drawnBy(table) : await import(`./components/${name}/${name}.js`);
    if (!table) file(`${name}.css`);
    // A component may always have something on screen, and then a fact changes that.
    const seen = (all) => JSON.stringify(all), without = seen(make()([], 0).drawn);
    for (const [kind, props] of Object.entries({ ...EXAMPLES, ...OVER[name] })) {
      const look = make(), { drawn } = look(facts({ [kind]: kind === "crowd" ? { messages: 0 } : props }), 0);
      const all = kind === "crowd" ? look(facts({ crowd: props }), 0).drawn : drawn;
      assert.equal(seen(all) !== without, named.includes(kind), kind);
      for (const one of all) assert.ok(kinds[one.kind]?.default && parts.includes(one.part), `${one.kind} in ${one.part}`);
    }
  });
}

/** What rules wait for. A table with `draw` can show them. */
const FOR_RULES = ["voice", "reader"];

test("every fact of the contract is shown by a component or by the page itself, or is for rules", () => {
  assert.deepEqual([...Object.keys(EXAMPLES), "effect", "theme", ...FOR_RULES].sort(), Object.keys(schema.props).sort());
});

test("no component imports another, so that each can be on alone, and only those of a set share its files", () => {
  for (const name of names) {
    for (const file of readdirSync(new URL(`./components/${name}/`, import.meta.url)).filter((file) => file.endsWith(".js"))) {
      const code = readFileSync(new URL(`./components/${name}/${file}`, import.meta.url), "utf8");
      const set = readFileSync(new URL(`./components/${name}/component.toml`, import.meta.url), "utf8").match(/^set = "([a-z-]+)"/m)?.[1] ?? "none";
      for (const [, from] of code.matchAll(/from "([^"]+)"/g)) assert.match(from.replace(`/sets/${set}/`, "/kinds/"), /^(\.\/[a-z-]+|\.\.\/\.\.\/(kit|facts|kinds\/[a-z]+))\.js$/, file);
    }
  }
});

test("no kind of the wires is left over", () => {
  const look = wires();
  const used = [EXAMPLES, { crowd: { messages: 2 }, job: { state: "working" } }].flatMap((all) => [...shown(look, all).values()]);
  assert.deepEqual([...new Set(used.map(({ kind }) => kind))].sort(), Object.keys(onWires).sort());
  assert.deepEqual([...new Set(used.map(({ part }) => part))].sort(), [...parts].sort());
});

test("each message moves a bird, there are never too many, and they fly off", () => {
  const look = wires();
  const birds = (messages, now) => [...shown(look, { crowd: { messages } }, now).values()].filter(({ kind }) => kind === "bird");
  assert.equal(birds(7, 0).length, 0, "a page that was opened later knows none of them");
  for (let i = 1; i <= 12; i++) assert.equal(birds(7 + i, i * 1_000).length, i, "one each while there is room");
  assert.equal(birds(19, 13_000).length, 12, "the same count is no message");
  const hops = birds(20, 14_000);
  assert.deepEqual([hops.length, hops.find(({ id }) => id === "bird-0").props.message], [12, 20], "then the one that sat longest");
  assert.equal(birds(20, 47_000).length, 11);
  assert.equal(birds(20, 59_000).length, 0);
  assert.equal(birds(1, 60_000).length, 0, "the hub started again");
  assert.equal(birds(2, 61_000).length, 1);
  assert.deepEqual(look([], 61_000).drawn.map(({ id }) => id), ["line", "pole", "bird-1"], "the line is there without any news");
});

test("the page is told when the next bird leaves", () => {
  const look = wires();
  const until = (messages, now) => look(facts({ crowd: { messages } }), now).until;
  assert.deepEqual([until(0, 0), until(1, 1_000), until(2, 5_000), until(2, 46_000)], [Infinity, 46_000, 46_000, 50_000]);
});

test("a new vote sends the bird that came last to its sign, and the winner stays", () => {
  const look = wires();
  const vote = (messages, counts, more) => shown(look, { crowd: { messages }, vote: { state: "open", answers: counts, ...more } });
  const on = (all) => [...all.values()].filter(({ kind }) => kind === "bird").map(({ props }) => props.on).sort();
  vote(0, answers(0, 0));
  for (const messages of [1, 2, 3]) vote(messages, answers(0, 0));
  const one = vote(3, answers(0, 1));
  assert.deepEqual([on(one), one.get("bird-2").props.on], [["line", "line", "vote-2"], "vote-2"]);
  assert.deepEqual(on(vote(3, answers(0, 1))), ["line", "line", "vote-2"], "once");
  assert.deepEqual(on(vote(3, answers(40, 1))), ["vote-1", "vote-1", "vote-2"], "no more than there are");
  const over = answers(40, 1);
  over[0].won = true;
  const end = vote(3, over, { state: "done" });
  assert.deepEqual([...end.keys()].filter((id) => id.startsWith("vote")), ["vote", "vote-1"]);
  assert.equal(end.get("vote-1").props.tone, "done");
  assert.deepEqual(on(shown(look, { crowd: { messages: 3 } })), ["line", "line", "line"], "after it they are back");
});

test("a raid is a flock that is never too big, and the next one moves the same birds", () => {
  const raid = (viewers, id) => ({ id, kind: "raid", props: { viewers }, live: true });
  const look = wires();
  const flock = (all) => look(all, 0).drawn.filter(({ kind }) => kind === "bird");
  const few = flock([raid(3, "raid-7")]);
  assert.deepEqual(few.map(({ id, props }) => [id, props.turn, props.message]), [["raid-0", 0, "raid-7"], ["raid-1", 1, "raid-7"], ["raid-2", 2, "raid-7"]]);
  const many = flock([raid(3, "raid-7"), raid(5_000, "raid-9")]);
  assert.deepEqual([many.length, new Set(many.map(({ id }) => id)).size, many[0].props.message], [24, 24, "raid-9"]);
});

test("what cannot be read is told once, what is for others is left to them, and the rest is still shown", (t) => {
  const told = t.mock.method(console, "error", () => {});
  const look = wires();
  const all = { nap: {}, toString: {}, vote: {}, raid: { viewers: "many" }, crowd: { messages: 1 }, notice: {} };
  for (let i = 0; i < 2; i++) assert.deepEqual([...shown(look, all).keys()], ["line", "pole", "notice"]);
  assert.equal(told.mock.callCount(), 1, "a vote without answers");
});

test("the panel has what matters most in full, and a line for each other thing", async () => {
  const { default: panel } = await import("./components/panel/panel.js");
  const items = (all) => panel()(facts(all), 0).drawn.filter(({ part }) => part === "news").map(({ id, props }) => [id, props.small]);
  const answers = [{ call: "!1", text: "a", count: 1, won: false }, { call: "!2", text: "b", count: 2, won: true }];
  const all = { notice: {}, job: { state: "working" }, vote: { state: "open", answers }, work: { work: "reply", title: "x" } };
  assert.deepEqual(items(all), [["vote", false], ["job-job", true], ["work", true], ["notice", true]]);
  assert.deepEqual(items({ notice: {}, work: all.work, job: { state: "done" } }).slice(0, 2), [["job-job", false], ["work", true]]);
  assert.deepEqual(items({ crowd: { messages: 3 }, usage: {}, work: { work: "reply", title: "" } }), [], "the strip has these");
  const rows = (state) => shown(panel(), { vote: { state, answers } }).get("vote").props.rows.map(({ call }) => call);
  assert.deepEqual([rows("open"), rows("done")], [["!1", "!2"], ["!2"]]);
});

test("any number of jobs fit, with what ended first and a count of the rest", async () => {
  const job = (id, state) => ({ id, kind: "job", props: { who: id, what: "x", note: "", state }, live: true });
  const many = [job("old", "done"), ...Array.from({ length: 30 }, (_, i) => job(`n${i}`, "working"))];
  for (const [name, id] of [["job-card", ""], ["panel", "job-"]]) {
    const { default: look } = await import(`./components/${name}/${name}.js`);
    const titles = (all) => look()(all, 0).drawn.filter((one) => one.id.startsWith(id) && one.props.title).map(({ props }) => props.title);
    assert.deepEqual(titles(many).sort(), ["+27", "n27", "n28", "n29", "old"], name);
    assert.equal(titles(many.slice(0, 5)).length, 5, "all of them as long as there is room");
  }
});

test("what is drawn has its order from what it is", async () => {
  const order = (all) => [...shown(wires(), all).keys()].slice(2);
  const { default: caption } = await import("./components/caption/caption.js");
  assert.deepEqual(order({ notice: {}, usage: {}, work: { work: "reply", title: "x" }, job: { state: "done" } }), ["job-job", "lamp-reply", "thinking-reply", "usage", "notice"]);
  assert.deepEqual(order({ work: { work: "session", title: "" } }), ["lamp-session"], "a light, and no card");
  const host = (id, past) => ({ id, kind: "caption", props: { by: "host", text: "x", past } });
  const captions = [{ id: "hers", kind: "caption", props: { by: "persona", text: "x" } }, host("now", false), host("before", true)];
  assert.deepEqual(caption()(captions, 0).drawn.map(({ id }) => id), ["before", "now", "hers"]);
});

test("the names around the hub do not meet and stay in the picture, however many there are", async () => {
  const { ring } = await import("./components/flow/flow.js");
  for (let of = 1; of <= 24; of++) {
    const boxes = ring(Array.from({ length: of }, () => "a-program-with-a-long-name")).map(({ name, at: [x, y], anchor }) => {
      const wide = 2.4 * name.length, left = x - { start: 0, middle: wide / 2, end: wide }[anchor];
      return { left, right: left + wide, top: y - 3.2, low: y + 1 };
    });
    boxes.forEach((a, i) => {
      assert.ok(a.left > -61 && a.right < 61 && a.top > -46 && a.low < 46, `${i} of ${of}`);
      for (const b of boxes.slice(0, i)) assert.ok(a.left >= b.right || b.left >= a.right || a.top >= b.low || b.top >= a.low, `${i} of ${of}`);
    });
  }
});

test("a line of chat has its name apart, for the colour of the viewer", async () => {
  const { default: chat } = await import("./components/chat/chat.js");
  const [one] = chat()(facts({ message: { name: "V", text: "hi", color: "#00f", about: "m" } }), 0).drawn;
  assert.deepEqual(one.props, { name: "V:", text: "hi", color: "#00f", about: "m" });
});

test("how long something is on is told in minutes, and not in the first one", async () => {
  const { lasted } = await import("./components/now-card/now.js");
  const told = [-5, 59, 60, 3_599, 3_600, 3_660, 36_300].map((seconds) => lasted(seconds * 1_000));
  assert.deepEqual(told, ["", "", "1 min", "59 min", "1 h", "1 h 1 min", "10 h 5 min"]);
});

test("a caption has a name only if there are several personas, and each has a colour of its own", async () => {
  const { default: caption } = await import("./components/caption/caption.js");
  const cast = ["ene", "kaz", "momo", "rin"];
  const who = (id, all = cast) => ({ id, name: id.toUpperCase(), cast: all });
  const says = (who) => shown(caption(), { caption: { by: "persona", text: "x", tone: "reply", who } }).get("caption").props;
  assert.deepEqual([says(who("kaz")).name, says(who("ene", ["ene"])).name, says(undefined).name], ["KAZ", undefined, undefined]);
  assert.deepEqual(cast.map((id) => says(who(id)).nth), [0, 1, 2, 3]);
});

test("a persona is the owner's picture, and without one nothing is drawn", async () => {
  const { default: persona } = await import("./components/persona/persona.js");
  const drawn = (props) => shown(persona(), { speaker: { talking: true, ...props } }).get("speaker");
  assert.equal(drawn({ src: "/media/ene.webp" }).props.src, "/media/ene.webp");
  assert.deepEqual([drawn({}), drawn({ src: null })], [undefined, undefined]);
});

test("a persona takes its places in turn, stays while it talks on, and leaves a taken place to the other", async () => {
  const { dress, stands } = await import("./facts.js");
  dress({ tia: { comes_from: ["right", "left"], caption: "bubble" }, bo: { comes_from: ["bottom-right", "top-left"] } });
  const at = (now, ...ids) => ids.length ? [...stands(ids.map((id) => ({ id, kind: "speaker", props: { src: "/media/a.png", who: { id } } })), now).values()] : void stands([], now);
  assert.deepEqual([at(0, "tia"), at(9_000, "tia")], [["right"], ["right"]], "a long line");
  at(10_000);
  assert.deepEqual(at(11_000, "tia"), ["right"], "it goes on at once");
  assert.deepEqual(at(12_000, "tia", "bo"), ["right", "top-left"], "the first place of bo is taken");
  at(13_000);
  assert.deepEqual(at(20_000, "tia"), ["left"]);
  at(21_000);
  assert.deepEqual([at(30_000, "tia", "bo"), at(30_000, "nobody")], [["right", "top-left"], [undefined]], "without a look it is where the owner put it");
  const { default: caption } = await import("./components/caption/caption.js");
  const { default: persona } = await import("./components/persona/persona.js");
  at(40_000);
  const who = { id: "tia", name: "Tia", cast: ["tia"] };
  const all = { speaker: { talking: true, src: "/media/a.png", who }, caption: { by: "persona", text: "hi", tone: "reply", who } };
  const [said, seen] = [caption, persona].map((make) => shown(make(), all, 50_000));
  assert.deepEqual([said.get("caption").props.side, seen.get("speaker").props.side], ["left", "left"], "both know the same place");
  assert.deepEqual([said.get("caption").props.look.caption, said.get("caption").props.look.words, seen.get("speaker").props.said], ["bubble", "rise", "hi"]);
  dress(null);
});

test("every look that the settings allow is drawn", () => {
  const rust = readFileSync(new URL("../crates/settings/src/look.rs", import.meta.url), "utf8");
  const css = (name) => readFileSync(new URL(`./components/${name}/${name}.css`, import.meta.url), "utf8");
  const words = (name) => rust.match(new RegExp(`pub enum ${name} \\{([^}]*)\\}`))[1].match(/^    [A-Z]\w+/gm).map((one) => one.trim().toLowerCase());
  for (const one of words("Moves")) assert.ok(one === "still" || css("persona").includes(`[data-moves="${one}"]`), one);
  for (const one of words("Caption")) assert.ok(css("caption").includes(`[data-caption="${one}"]`), one);
  for (const one of words("Words")) assert.ok(css("caption").includes(`[data-words="${one}"]`), one);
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
