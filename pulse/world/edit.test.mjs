import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";
import { moments } from "./edit/facts.js";
import { add, grouped, history, inOne, inView, kept, move, remove, startOf, toEdit, wrongName } from "./edit/model.js";
import { dragged, linesOf } from "./edit/snap.js";

const pie = { name: "vote-pie", shows: ["vote"], size: { width: 17, height: 36 }, scales: true, lacks: [] };
const wires = { name: "wires", shows: ["crowd", "raid", "vote"], size: null, scales: true, lacks: [] };
const view = (components = []) => ({ name: "wide", canvas: [1920, 1080], sound: true, components });
const from = { x: 20, y: 20, width: 20, height: 10 };
const how = { reach: { x: 1, y: 1 }, lines: linesOf([]), keeps: false };

test("a new component is in the middle in its own size, and never larger than the canvas", () => {
  assert.deepEqual(startOf(pie, [1920, 1080]), { x: 41.5, y: 32, width: 17, height: 36 });
  const upright = startOf(pie, [1080, 1920]);
  assert.ok(Math.abs(upright.width * 10.8 - 17 * 19.2) < 1 && Math.abs(upright.height * 19.2 - 36 * 10.8) < 1, "as many pixels");
  for (const canvas of [[1080, 1920], [400, 400], [8000, 100]]) {
    const { x, y, width, height } = startOf({ ...pie, size: { width: 72, height: 42 } }, canvas);
    assert.ok(x >= 0 && y >= 0 && x + width <= 100.01 && y + height <= 100.01, `${canvas}`);
  }
});

test("letters that keep their size have the same height on an upright canvas", () => {
  const ticker = { ...pie, size: { width: 100, height: 4 }, scales: false }, { width, height } = startOf(ticker, [1080, 1920]);
  assert.equal(width, 100);
  assert.ok(Math.abs(height * 19.2 - 4 * 10.8) < 1);
});

test("it comes in front, once, and what fills the canvas goes behind", () => {
  const both = add(add(view(), pie), wires);
  assert.deepEqual(both.components.map(({ name }) => name), ["wires", "vote-pie"]);
  assert.equal(add(both, pie), both);
  assert.deepEqual(move(both, "wires", 1).components.map(({ name }) => name), ["vote-pie", "wires"]);
  assert.equal(move(both, "wires", -1), both);
  assert.deepEqual(remove(both, "wires").components.map(({ name }) => name), ["vote-pie"]);
});

test("the hub is told places in percent, and the text only if it is another", () => {
  const state = { theme: "plain", views: [inOne(add(add(view(), pie), wires), "vote-pie", { at: { ...from, x: 1.23456 } })] };
  const [{ components: [all, one] }] = toEdit(state).views;
  assert.deepEqual(all, { name: "wires", at: {} });
  assert.deepEqual(one, { name: "vote-pie", at: { ...from, x: 1.23 } });
  assert.equal(toEdit(inView(state, "wide", (now) => inOne(now, "vote-pie", { text: 1.5 }))).views[0].components[1].at.text, 1.5);
});

test("a box never leaves the canvas for good", () => {
  assert.deepEqual(kept({ x: 500, y: -500, width: 20, height: 10 }), { x: 99, y: -9, width: 20, height: 10 });
  assert.deepEqual(kept({ x: 0, y: 0, width: 0, height: 900 }), { x: 0, y: 0, width: 1, height: 200 });
});

test("a box that is moved stops at a line that is near", () => {
  const free = dragged(from, null, { ...how, dx: 3, dy: 4 });
  assert.deepEqual(free, { at: { ...from, x: 23, y: 24 }, x: null, y: null });
  assert.deepEqual(dragged(from, null, { ...how, dx: -19.4, dy: 0 }), { at: { ...from, x: 0 }, x: 0, y: null }, "at the edge");
  assert.equal(dragged(from, null, { ...how, dx: 19.6, dy: 0 }).at.x, 40, "in the middle");
  const beside = linesOf([{ x: 60, y: 0, width: 10, height: 10 }, null]);
  assert.equal(dragged(from, null, { ...how, lines: beside, dx: 20.5, dy: 0 }).at.x, 40, "beside another");
  assert.equal(dragged(from, null, { ...how, dx: -19.4, dy: 0, reach: { x: 0, y: 0 } }).at.x, 20 - 19.4, "not with Alt");
});

test("a box that is pulled keeps its other side, and its shape if it should", () => {
  assert.deepEqual(dragged(from, { x: -1, y: 0 }, { ...how, dx: -5, dy: 9 }).at, { x: 15, y: 20, width: 25, height: 10 });
  assert.deepEqual(dragged(from, { x: 1, y: 1 }, { ...how, dx: 3, dy: 4 }).at, { x: 20, y: 20, width: 23, height: 14 });
  const { at } = dragged(from, { x: -1, y: -1 }, { ...how, keeps: true, dx: -10, dy: 0 });
  assert.deepEqual(at, { x: 10, y: 15, width: 30, height: 15 });
  const small = dragged(from, { x: 1, y: 1 }, { ...how, dx: -90, dy: -90 }).at;
  assert.deepEqual([small.width, small.height], [1, 1]);
  const stops = dragged(from, { x: 1, y: 1 }, { ...how, keeps: true, dx: 9.5, dy: 0 });
  assert.deepEqual([stops.at.width, stops.at.height, stops.x, stops.y], [30, 15, 50, null]);
});

test("changes are undone one by one, and the same one in a row at once", () => {
  const past = history(), [a, b, c, d] = ["a", "b", "c", "d"].map((theme) => ({ theme, views: [] }));
  past.keep(a, "", 0);
  past.keep(b, "move", 10);
  past.keep(c, "move", 20);
  assert.equal(past.undo(d), b);
  assert.equal(past.undo(b), a);
  assert.equal(past.undo(a), undefined);
  assert.equal(past.redo(a), b);
  past.keep(b, "", 30);
  assert.deepEqual(past.can, { undo: true, redo: false });
});

test("a view has a name for an address, and its own", () => {
  const state = { theme: "plain", views: [view()] };
  assert.equal(wrongName(state, "phone-2"), "");
  for (const name of ["", "Phone", "a b", "wide", "x".repeat(31)]) assert.ok(wrongName(state, name), name);
});

test("components are found by their name and by what they show", () => {
  const goal = { ...pie, name: "goal", shows: ["my-goal"] };
  const some = [["deck-cast", "cast", "speaker"], ["deck-crowd", "crowd", "usage", "work"], ["deck-vote", "vote"]].map(([name, ...shows]) => ({ ...pie, name, shows }));
  const names = (search) => grouped([pie, goal, ...some], search).map(([group, some]) => [group, ...some.map(({ name }) => name)]);
  assert.deepEqual(names(""), [["Chat", "deck-crowd"], ["Votes", "vote-pie", "deck-vote"], ["Personas", "deck-cast"], ["Your own", "goal"]]);
  assert.deepEqual(names("VOTE pie"), [["Votes", "vote-pie"]]);
  assert.deepEqual(names("deck"), [["Chat", "deck-crowd"], ["Votes", "deck-vote"], ["Personas", "deck-cast"]]);
  assert.deepEqual(names("nothing"), []);
});

test("every component that comes with Pulse has something to show in the editor", () => {
  const { everything } = moments([]), kinds = new Set(everything.facts.map(({ kind }) => kind));
  const root = new URL("./components/", import.meta.url);
  for (const name of readdirSync(root)) {
    const text = readFileSync(new URL(`${name}/component.toml`, root), "utf8");
    const shows = /shows = (\[[^\]]+\]|"[^"]+")/.exec(text)[1].match(/[a-z]+/g);
    assert.ok(shows.some((kind) => kinds.has(kind)), name);
  }
  assert.equal(moments([{ id: "ene", name: "Ene", src: "/media/a.webp" }]).talk.facts[0].props.src, "/media/a.webp");
});
