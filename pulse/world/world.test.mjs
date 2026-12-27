import assert from "node:assert/strict";
import { readFileSync, readdirSync, statSync } from "node:fs";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { drawn } from "./drawn.js";
import { empty, expire, reduce } from "./reduce.js";
import { lasted, only, people, SHOWS } from "./kinds/news.js";
import { kinds as onWires, parts, wires } from "./kinds/wires/look.js";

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

test("the core of the page stays within 1,000 lines, and each file of a component, kind, effect and the editor within 200", () => {
  const root = fileURLToPath(new URL(".", import.meta.url));
  const files = readdirSync(root, { recursive: true })
    .map((name) => String(name).replaceAll("\\", "/"))
    .filter((name) => !name.endsWith(".test.mjs") && statSync(root + name).isFile());
  const lines = (name) => readFileSync(root + name, "utf8").split("\n").length;
  const small = (name) => /^(components|kinds|effects|edit)\/.*\.(js|css|toml|html)$/.test(name);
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
    return { isConnected: true, dataset: {}, style: {}, closest: () => null, firstChild: null, innerHTML: "", paths, querySelectorAll: () => paths };
  };
  const run = (most = 2000) => { for (let i = 0; i < most; i++) { const f = frames.shift(); if (!f) return i; f((now.ms += 16)); } return Infinity; };
  return { el, run, now };
}

test("the line swings when it is touched, comes to rest, and then draws no frame", async (t) => {
  const { el, run } = browser(t);
  const [{ default: line }, { place, wake }] = await Promise.all([import("./kinds/wires/line.js"), import("./kit.js")]);
  const [wire, sitter] = [el(), el()];
  line(wire, { name: "line" });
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
  const [{ default: line }, { place }] = await Promise.all([import("./kinds/wires/line.js"), import("./kit.js")]);
  const [wire, effect] = [el(), el()], drips = () => wire.paths[4].d;
  line(wire, { name: "line" });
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

test("a flock sits closer, and is told when there is no room", async (t) => {
  const { el, run } = browser(t);
  const [{ default: line }, { place }] = await Promise.all([import("./kinds/wires/line.js"), import("./kit.js")]);
  const wire = el();
  line(wire, { name: "line" });
  const { seat } = place("line");
  const seats = Array.from({ length: 99 }, () => seat(el(), true));
  const sat = seats.filter((x) => x !== null).sort((a, b) => a - b);
  assert.ok(sat.length > 30 && sat.length < 99, `${sat.length} sit`);
  assert.ok(sat.every((x, i) => !i || x - sat[i - 1] > 1.4), "nobody sits on another");
  assert.notEqual(seat(el()), null, "a message always finds a seat");
  wire.isConnected = false;
  run();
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
  const files = ["./components/", "./kinds/"].flatMap((from) => { const root = new URL(from, import.meta.url); return readdirSync(root, { recursive: true }).map((name) => new URL(String(name).replaceAll("\\", "/"), root)); });
  const code = files.filter(({ pathname }) => /\.(js|css)$/.test(pathname)).map((file) => readFileSync(file, "utf8")).join("");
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
  const { el, run } = browser(t);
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
  run();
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
  caption: { by: "persona" }, notice: {}, now: { text: "x" },
  cast: { personas: [{ id: "ene", name: "Ene", src: null }] },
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

for (const name of names) {
  test(`${name} draws the facts that its component.toml names and no other, with what it has`, async () => {
    const file = (end) => readFileSync(new URL(`./components/${name}/${end}`, import.meta.url), "utf8");
    const table = tableOf(name);
    const named = table ? [table.shows] : file("component.toml").match(/^shows = \[(.*)\]/m)[1].match(/\w+/g);
    const { default: make, kinds, parts = [undefined] } = table ? drawnBy(table) : await import(`./components/${name}/${name}.js`);
    if (!table) file(`${name}.css`);
    // A component may always have something on screen, and then a fact changes that.
    const seen = (all) => JSON.stringify(all), without = seen(make()([], 0).drawn);
    for (const [kind, props] of Object.entries(EXAMPLES)) {
      const look = make(), { drawn } = look(facts({ [kind]: kind === "crowd" ? { messages: 0 } : props }), 0);
      const all = kind === "crowd" ? look(facts({ crowd: props }), 0).drawn : drawn;
      assert.equal(seen(all) !== without, named.includes(kind), kind);
      for (const one of all) assert.ok(kinds[one.kind]?.default && parts.includes(one.part), `${one.kind} in ${one.part}`);
    }
  });
}

/** What rules wait for, and numbers. A table with `draw` can show them. */
const FOR_OTHERS = ["voice", "reader", "chat", "evening", "flow"];

test("every fact of the contract is shown by a component or by the page itself, or is left to rules and tables", () => {
  assert.deepEqual([...Object.keys(EXAMPLES), "effect", "theme", ...FOR_OTHERS].sort(), Object.keys(schema.props).sort());
});

test("no component imports another, so that each can be on alone", () => {
  for (const name of names) {
    for (const file of readdirSync(new URL(`./components/${name}/`, import.meta.url)).filter((file) => /\.(js|css)$/.test(file))) {
      const code = readFileSync(new URL(`./components/${name}/${file}`, import.meta.url), "utf8");
      for (const [, from] of code.matchAll(/(?:from|@import) "([^"]+)"/g)) assert.match(from, /^(\.\/[a-z-]+|\.\.\/\.\.\/(kit|facts|kinds\/([a-z]+\/)?[a-z]+))\.(js|css)$/, file);
    }
  }
});

test("the small components have one name for each kind of news, in every look", () => {
  const looks = Map.groupBy(names.filter((name) => name.includes("-")), (name) => name.split("-")[0]);
  assert.ok(looks.size >= 8);
  for (const [look, all] of looks) {
    assert.deepEqual(all.map((name) => name.split("-")[1]).sort(), Object.keys(SHOWS).sort(), look);
    for (const name of all) {
      const shows = readFileSync(new URL(`./components/${name}/component.toml`, import.meta.url), "utf8").match(/^shows = \[(.*)\]/m)[1].match(/\w+/g);
      assert.deepEqual(shows, SHOWS[name.split("-")[1]], name);
    }
  }
});

test("each small component calls the place of its voice by its own name, so that no two move each other", async () => {
  const caption = [{ id: "c", kind: "caption", props: { by: "persona", text: "hi", who: { id: "ene", name: "Ene" } }, live: true }];
  for (const name of names.filter((name) => name.endsWith("-says"))) {
    const { default: make } = await import(`./components/${name}/${name}.js`);
    assert.deepEqual(make()(caption, 0).drawn.filter(({ kind }) => kind === "voice").map(({ props }) => props.on), [name]);
  }
});

test("several people may be called at once, and one that nobody listed is there too", () => {
  const who = (id) => ({ id, name: id });
  const all = people([{ kind: "cast", props: { personas: [who("ene"), who("kaz")] } }, ...["kaz", "ana"].map((id) => ({ kind: "speaker", props: { who: who(id), talking: id === "ana" } }))]);
  assert.deepEqual(all.map(({ id, does }) => [id, does]), [["ene", "waits"], ["kaz", "thinks"], ["ana", "talks"]]);
});

test("any number of jobs fit in every look, with what ended and a count of the rest", async () => {
  const many = Array.from({ length: 30 }, (_, i) => ({ id: `n${i}`, kind: "job", props: { who: `n${i}`, what: "x", note: "", state: i ? "working" : "done" }, live: true }));
  for (const name of names.filter((name) => name.endsWith("-job"))) {
    const { default: make } = await import(`./components/${name}/${name}.js`), told = JSON.stringify(make()(many, 0).drawn).replace(/"letter":"(.)"/g, "$1");
    assert.match(told, /\+2[5-9]/, name);
    assert.match(told, /"n0"|"N0"/, name);
    assert.ok(make()(many, 0).drawn.length <= 12, name);
  }
});

test("how long something is on is told in minutes, and not in the first one", () => {
  const told = [-5, 59, 60, 3_599, 3_600, 3_660, 36_300].map((seconds) => lasted(seconds * 1_000));
  assert.deepEqual(told, ["", "", "1 min", "59 min", "1 h", "1 h 1 min", "10 h 5 min"]);
  const { until } = only("now", () => () => ({ drawn: [], until: Infinity }))()([{ id: "now", kind: "now", props: { text: "x", since: 0 } }], 5);
  assert.ok(until > 5 && until <= 60_005, "and it is counted on");
});

test("no kind of the wires is left over", () => {
  const used = Object.keys(SHOWS).flatMap((role) => { const look = wires(role)(); look(facts({ crowd: { messages: 0 } }), 0); return look(facts(EXAMPLES), 0).drawn; });
  assert.deepEqual([...new Set(used.map(({ kind }) => kind))].sort(), Object.keys(onWires).sort());
  assert.deepEqual([...new Set(used.map(({ part }) => part))].sort(), [...parts].sort());
});

test("each message moves a bird, there are never too many, and they fly off", () => {
  const look = wires("crowd")();
  const at = (messages, now) => look(facts({ crowd: { messages } }), now), birds = (...of) => at(...of).drawn.filter(({ kind }) => kind === "bird");
  assert.equal(birds(7, 0).length, 0, "a page that was opened later knows none of them");
  for (let i = 1; i <= 8; i++) assert.equal(birds(7 + i, i * 1_000).length, i, "one each while there is room");
  assert.equal(birds(15, 9_000).length, 8, "the same count is no message");
  const hops = birds(16, 10_000);
  assert.deepEqual([hops.length, hops.find(({ id }) => id === "bird-0").props.message], [8, 16], "then the one that sat longest");
  assert.equal(at(16, 10_000).until, 47_000, "the page is told when the next one leaves");
  assert.equal(birds(16, 47_000).length, 7);
  assert.equal(birds(16, 60_000).length, 0);
  assert.equal(birds(1, 61_000).length, 0, "the hub started again");
});

test("a raid is a flock that is never too big, beside how many came", () => {
  const drawn = wires("raid")()([{ id: "raid-0", kind: "raid", props: { viewers: 5_000 }, live: true }], 0).drawn;
  assert.equal(drawn.filter(({ kind }) => kind === "bird").length, 16);
  assert.deepEqual([drawn.find(({ kind }) => kind === "hung").props.title, new Set(drawn.map(({ id }) => id)).size], ["+5000", drawn.length]);
});

test("what hangs goes along with the line, pulls on it, and comes to rest", async (t) => {
  const { el, run } = browser(t);
  globalThis.getComputedStyle = () => ({ fontSize: "26px" });
  t.after(() => { delete globalThis.getComputedStyle; });
  const [{ default: line }, { place, wake }, { hang }] = await Promise.all([import("./kinds/wires/line.js"), import("./kit.js"), import("./kinds/wires/hung.js")]);
  const box = { clientWidth: 600 }, inBox = (more) => Object.assign(el(), { closest: () => box }, more), wire = inBox(), sign = inBox({ offsetLeft: 200, offsetWidth: 200 });
  sign.dataset.live = "";
  line(wire, { name: "sign" });
  run();
  const before = place("sign").at(30)[1];
  hang(sign, "sign", 300);
  const frames = run();
  assert.ok(frames > 20 && frames < 900, `${frames} frames`);
  assert.ok(place("sign").at(30)[1] > before + 0.1, "it bears the weight");
  assert.ok(Math.abs(Number(sign.style.translate.match(/([\d.]+)px/)[1]) - 10 * place("sign").at(30)[1]) < 1, "and hangs from where that is");
  sign.dataset.leaving = "";
  wake();
  run();
  assert.ok(Math.abs(place("sign").at(30)[1] - before) < 0.1);
  wire.isConnected = sign.isConnected = false;
});

test("a message, the wind and the rain move the strip, and then it draws no frame", async (t) => {
  const { el, run, setAir, wake } = await weather(t);
  const [{ default: surface }, { default: beat }] = await Promise.all([import("./kinds/panel/surface.js"), import("./kinds/panel/beat.js")]);
  const path = { setAttribute(_, d) { this.d = d; } }, message = el();
  const strip = Object.assign(el(), { querySelector: () => path }), sky = el();
  const high = () => Math.max(...[...path.d.matchAll(/v([\d.]+)/g)].map(([, one]) => Number(one)));
  surface(strip, { name: "strip" });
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
    setAir(sky, {}, 0);
    assert.ok(run() < 500, `${what} is over`);
  }
  strip.isConnected = false;
  wake();
  run();
});

test("what cannot be read is told once, what is for others is left to them, and the rest is still shown", (t) => {
  const told = t.mock.method(console, "error", () => {}), look = wires("vote")();
  for (let i = 0; i < 2; i++) assert.deepEqual([...shown(look, { nap: {}, toString: {}, vote: {} }).keys()], []);
  assert.equal(told.mock.callCount(), 1, "a vote without answers");
});

test("the words of the host stay above the answer of a persona", async () => {
  const { default: caption } = await import("./components/caption/caption.js");
  const host = (id, past) => ({ id, kind: "caption", props: { by: "host", text: "x", past } });
  const captions = [{ id: "hers", kind: "caption", props: { by: "persona", text: "x" } }, host("now", false), host("before", true)];
  assert.deepEqual(caption()(captions, 0).drawn.map(({ id }) => id), ["before", "now", "hers"]);
});

test("a line of chat has its name apart, for the colour of the viewer", async () => {
  const { default: chat } = await import("./components/chat/chat.js");
  const [one] = chat()(facts({ message: { name: "V", text: "hi", color: "#00f", about: "m" } }), 0).drawn;
  assert.deepEqual(one.props, { name: "V:", text: "hi", color: "#00f" });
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
