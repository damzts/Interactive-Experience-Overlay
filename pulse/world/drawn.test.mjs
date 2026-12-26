import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { drawn, fill } from "./drawn.js";
import { way } from "./kinds/trend.js";
import { left } from "./kinds/timer.js";
import { lengths } from "./kinds/bars.js";
import image, { address, reached } from "./kinds/image.js";
import count, { counted } from "./kinds/count.js";
import { lit } from "./kinds/lights.js";
import { part, short, tone } from "./kinds/number.js";

const props = (table, body, now = 0) => {
  const { look, kinds } = drawn({ shows: "it", ...table });
  const all = look([{ id: "one", kind: "it", props: body }, { id: "other", kind: "for-others", props: {} }], now).drawn;
  assert.equal(all.length, 1, "only its own kind");
  assert.ok(kinds[all[0].kind].default, all[0].kind);
  return all[0].props;
};

test("a value of the fact goes where its name is, and what is not there is nothing", () => {
  const body = { a: 5, b: { c: "x" }, list: [1], none: null, zero: 0 };
  assert.equal(fill("{a}", body), 5, "it stays a number");
  assert.deepEqual(fill("{list}", body), [1]);
  assert.equal(fill("{a} of {b.c}, {gone}{none}{b}{zero}", body), "5 of x, 0");
  assert.equal(fill("{c} degrees", { c: 21.456789 }), "21.46 degrees", "not more digits than one can read");
  for (const text of ["{gone}", "{b.gone.more}", "{constructor}", "{b.toString}"]) assert.equal(fill(text, body), undefined, text);
  assert.equal(fill(40, body), 40);
});

test("each shape fits facts that have nothing to do with each other", () => {
  assert.partialDeepStrictEqual(props({ as: "number", title: "Room", value: "{celsius}", unit: "°C" }, { celsius: 21 }), { title: "Room", value: 21, unit: "°C" });
  assert.partialDeepStrictEqual(props({ as: "number", title: "{name}", value: "{hp.now}", most: "{hp.full}" }, { name: "Boss", hp: { now: 3, full: 9 } }), { title: "Boss", value: 3, most: 9 });
  assert.partialDeepStrictEqual(props({ as: "text", text: "{song} by {artist}" }, { song: "A", artist: "B" }), { text: "A by B" });
  const rows = (table, body) => props({ as: "list", at_most: 2, ...table }, body).rows;
  assert.deepEqual(rows({ rows: "{players}", text: "{name}", value: "{points}" }, { players: [{ name: "Ana", points: 3 }, { name: "Bo", points: 1 }, { name: "Cy", points: 0 }] }), [{ text: "Ana", value: 3 }, { text: "Bo", value: 1 }]);
  assert.deepEqual(rows({ rows: "{todo}", text: "- {it}" }, { todo: ["milk"] }), [{ text: "- milk", value: undefined }]);
  assert.deepEqual(rows({ rows: "{score}", text: "{key}", value: "{value}" }, { score: { Blue: 2, Red: 0 } }), [{ text: "Blue", value: 2 }, { text: "Red", value: 0 }]);
  const most = { as: "dial", value: "{hp.now}", most: "{hp.full}" };
  assert.partialDeepStrictEqual(props(most, { hp: { now: 3, full: 9 } }), { value: 3, most: 9 });
  assert.partialDeepStrictEqual(props(most, {}), { value: undefined, most: undefined });
  const score = { score: { Red: 1, Blue: 3, Green: 2 } };
  assert.deepEqual(rows({ as: "bars", rows: "{score}", text: "{key}", value: "{value}" }, score), [{ text: "Red", value: 1 }, { text: "Blue", value: 3 }], "in their order, and not more");
  assert.deepEqual(rows({ as: "lights", rows: "{doors}", text: "{name}", lit: "{open}" }, { doors: [{ name: "Front", open: true }, { name: "Garden" }] }), [{ text: "Front", lit: true }, { text: "Garden", lit: undefined }]);
  for (const nothing of [{}, { players: null }, { players: 5 }]) assert.deepEqual(rows({ rows: "{players}", text: "{it}" }, nothing), []);
});

test("a fact picks the owner's picture, and what it says stays inside the folder", () => {
  const file = (body) => address(props({ as: "image", file: "sky/{effect}.png" }, body).file);
  assert.equal(file({ effect: "rain" }), "/media/sky/rain.png");
  assert.equal(file({ effect: 'a b"#?' }), "/media/sky/a%20b%22%23%3F.png");
  assert.equal(address(props({ as: "image", file: "{gone}" }, {}).file), "", "nothing");
});

test("a number picks the last picture that it has reached", () => {
  const steps = [{ from: 0, file: "calm.png" }, { from: 10, file: "busy.png" }, { from: 50, file: "{it}/wild.png" }];
  assert.deepEqual([-1, 0, 9.9, 10, "12", 999].map((value) => reached(value, steps)), [undefined, "calm.png", "calm.png", "busy.png", "busy.png", "{it}/wild.png"]);
  for (const value of [undefined, null, "", "?"]) assert.equal(reached(value, steps), undefined, `${value} is no number`);
  const file = (n) => props({ as: "image", value: "{n}", steps }, { n, it: "a" }).file;
  assert.deepEqual([file(3), file(60), file(undefined)], ["calm.png", "a/wild.png", undefined]);
});

test("a picture is there as often as the value says, and up to the most the rest is dim", (t) => {
  assert.deepEqual([counted(3, 5), counted("3"), counted(9, 5), counted(-1, 2), counted(2.9, 3)].map(({ all, full }) => [all, full]), [[5, 3], [3, 3], [5, 5], [2, 0], [3, 2]]);
  assert.deepEqual([counted(1e9), counted(2, 1e9)].map(({ all }) => all), [20, 20], "never too many");
  for (const value of [undefined, null, "", "?"]) assert.equal(counted(value, 5).all, 0, `${value} is no number, and not 0`);
  globalThis.document = { createElement: element };
  t.after(() => { delete globalThis.document; });
  const el = element("div"), dim = () => el.children.map((img) => img.on);
  count(el, props({ as: "count", file: "life.png", value: "{lives}", most: 3 }, { lives: 2 }));
  assert.deepEqual([dim(), el.children[0].src], [[false, false, true], "/media/life.png"]);
  const [first] = el.children;
  first.onload();
  count(el, { file: "life.png", value: 1, most: 2 });
  assert.ok(el.children[0] === first && !el.hidden);
  assert.deepEqual(dim(), [false, true]);
  count(el, { file: "life.png", value: undefined });
  assert.deepEqual([el.children.length, el.hidden], [0, true]);
});

test("a trend has the points of its last minutes, and one for each time that it was said", () => {
  const { look } = drawn({ shows: "it", as: "trend", value: "{v}", minutes: 1 });
  const say = (body, now) => look([{ id: "one", kind: "it", props: body }], now).drawn[0].props.points;
  const first = { v: 1 };
  assert.deepEqual(say(first, 0), [[0, 1]]);
  assert.deepEqual(say(first, 10_000), [[0, 1]], "the page drew again, and nothing was said");
  assert.deepEqual(say({ v: 1 }, 20_000), [[0, 1], [20_000, 1]]);
  assert.deepEqual(say({ v: "?" }, 30_000), [[0, 1], [20_000, 1]], "that is no number");
  assert.deepEqual(say({ v: 4 }, 70_000), [[20_000, 1], [70_000, 4]]);
  let points;
  for (let now = 100_000; now < 200_000; now += 50) points = say({ v: now }, now);
  assert.ok(points.length > 100 && points.length <= 480, `${points.length} points`);
  assert.equal(points.at(-1)[1], 199_950, "the newest is always there");
});

test("a trend fills its box, and one that never changes is a line in the middle", () => {
  assert.equal(way([[0, 5], [100, 10]], 100), "M0.0 30.0L100.0 0.0");
  assert.equal(way([[0, 5], [100, 10]], 100, 0, 10), "M0.0 15.0L100.0 0.0");
  assert.equal(way([[0, 7], [50, 7]], 100), "M50.0 15.0L100.0 15.0");
  assert.equal(way([], 100), "");
});

test("a timer goes to a moment or on from one, however that is written", () => {
  assert.equal(left(61_000, undefined, 0), "1:01");
  assert.equal(left(1, undefined, 0), "0:01");
  assert.equal(left(0, undefined, 5_000), "0:00", "it is over");
  assert.equal(left(undefined, 0, 3_725_900), "1:02:05");
  assert.equal(left("1970-01-01T00:00:10Z", undefined, 0), "0:10");
  assert.equal(left("soon", undefined, 0), "");
  assert.equal(left(undefined, undefined, 0), "", "the fact has no such value");
});

test("a timer to the end of its fact follows that, and is not there for a fact that stays", () => {
  const { look } = drawn({ shows: "it", as: "timer", title: "{why}", until: "end" });
  const seen = (expires_at) => look([{ id: "one", kind: "it", props: { why: "Tea", until: 5 }, expires_at }], 0).drawn.map((one) => one.props);
  assert.partialDeepStrictEqual(seen(300_000), [{ title: "Tea", until: 300_000 }]);
  assert.partialDeepStrictEqual(seen(400_000), [{ until: 400_000 }], "it was said again");
  assert.deepEqual(seen(undefined), []);
});

test("a number is as short as one can read it", () => {
  assert.deepEqual([21.34567, 5, "5", undefined, null, {}].map(short), ["21.35", "5", "5", "", "", ""]);
});

test("a value has a part of the way to the most, and none if one of them is no number", () => {
  assert.deepEqual([part(5, undefined, 10), part("15", 10, 20), part(-3, 0, 10), part(99, 0, 10)], [0.5, 0.5, 0, 1]);
  for (const [value, least, most] of [[undefined, 0, 10], ["?", 0, 10], [5, 0, undefined], [5, 0, "?"], [5, 10, 10], [null, 0, 10]]) {
    assert.equal(part(value, least, most), undefined, `${value} from ${least} to ${most}`);
  }
});

test("only what the owner names is a warning", () => {
  assert.equal(tone({ value: 1e9 }), "");
  assert.deepEqual([4, 5, 9, 10, "11"].map((value) => tone({ value, warn_below: 5, warn_above: 9 })), ["failed", "", "", "failed", "failed"]);
  for (const value of [undefined, null, "", "?"]) assert.equal(tone({ value, warn_below: 5 }), "", `${value} is no number`);
});

test("the longest bar is full, or what reaches the most", () => {
  assert.deepEqual(lengths([1, 4, "2"]), [0.25, 1, 0.5]);
  assert.deepEqual(lengths([1, 4, 20], 10), [0.1, 0.4, 1]);
  assert.deepEqual(lengths([2, 4], "?"), [0.5, 1], "a most that is no number is none");
  assert.deepEqual(lengths([undefined, "?", -2, 4, null]), [0, 0, 0, 1, 0]);
  assert.deepEqual([lengths([0, 0]), lengths([])], [[0, 0], []]);
});

test("a light is lit by what programs write for yes", () => {
  for (const yes of [true, 1, 0.5, "on", "true", "Ana"]) assert.equal(lit(yes), true, `${yes}`);
  for (const no of [false, 0, -1, NaN, "", " ", "0", "off", "Off", "false", "False", undefined, null, {}, []]) assert.equal(lit(no), false, `${no}`);
});

/** As much of an element as the lines of a card need. */
const element = (tag) => ({
  tag, children: [], textContent: "", part: "", on: false,
  classList: { add() {} },
  style: { setProperty(_, value) { this.part = value; } },
  get firstChild() { return this.children[0]; },
  append(...all) { for (const one of all) { one.home = this; this.children.push(one); } },
  getAttribute(name) { return this[name] ?? null; },
  setAttribute(name, value) { this[name] = value; },
  remove() { this.home.children.splice(this.home.children.indexOf(this), 1); },
  toggleAttribute(_, on) { this.on = on; },
});

test("bars, lights and lines keep their elements, so that a change can be seen to move", async (t) => {
  globalThis.document = { createElement: element };
  t.after(() => { delete globalThis.document; });
  const { default: bars } = await import("./kinds/bars.js"), { default: lights } = await import("./kinds/lights.js");
  const el = element("div");
  bars(el, { title: "Score", rows: [{ text: "Red", value: 1 }, { text: "Blue", value: 2 }] });
  const [name, red, blue] = el.children;
  bars(el, { title: "Score", rows: [{ text: "Red", value: 4 }, { text: "Blue" }, { text: "Green", value: 1 }] });
  assert.ok(el.children[0] === name && el.children[1] === red && el.children[2] === blue);
  assert.deepEqual(el.children.slice(1).map((line) => [line.children[0].textContent, line.children[1].textContent, line.children[2].style.part]), [["Red", "4", "1"], ["Blue", "", "0"], ["Green", "1", "0.25"]]);
  bars(el, { rows: [{ text: "Red", value: 4 }] });
  assert.deepEqual(el.children, [name, red], "what is gone leaves");
  const other = element("div");
  lights(other, { rows: [{ text: "Front", lit: true }, { text: "Garden" }] });
  lights(other, { rows: [{ text: "Front", lit: "off" }, { text: "Garden", lit: 1 }] });
  assert.deepEqual(other.children.slice(1).map((line) => [line.children[1].textContent, line.children[0].on]), [["Front", false], ["Garden", true]]);
});

test("what a table draws fades for as long as it stays", async () => {
  const [, seconds] = /\.drawn > \.prop[^{]*\{ transition: opacity ([\d.]+)s/.exec(readFileSync(new URL("./world.css", import.meta.url), "utf8"));
  for (const name of ["bars", "card", "count", "dial", "image", "lights", "list", "number", "timer", "trend"]) {
    assert.equal((await import(`./kinds/${name}.js`)).LEAVE_MS, 1000 * Number(seconds), name);
  }
});

test("a picture takes room only while it is there, and is not loaded again for nothing", (t) => {
  globalThis.document = { createElement: element };
  t.after(() => { delete globalThis.document; });
  const el = element("div");
  image(el, { file: "a.png" });
  const [img] = el.children;
  assert.deepEqual([img.src, el.hidden], ["/media/a.png", true], "not before it is loaded");
  img.onload();
  assert.equal(el.hidden, false);
  let loads = 0;
  img.setAttribute = (_, value) => { img.src = value; loads++; };
  image(el, { file: "a.png" });
  assert.equal(loads, 0);
  image(el, { file: "b.png" });
  assert.deepEqual([img.src, el.hidden, el.children.length], ["/media/b.png", false, 1], "the one before stays until then");
  img.onerror();
  assert.equal(el.hidden, true, "no such file");
  img.onload();
  image(el, { file: undefined });
  assert.deepEqual([img.src, el.hidden], ["", true]);
});
