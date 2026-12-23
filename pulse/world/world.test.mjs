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

test("a prop keeps its area until told otherwise, and starts in the world", () => {
  const state = play([ready, stage, put, merge]);
  assert.deepEqual(["back", "new", "front"].map((id) => prop(state, id).area), ["world", "chat", "caption"]);
  const signal = (body) => ({ t: "signal", topic: "stage.put", body });
  const moved = play([stage, signal({ id: "back", kind: "text", area: "chat" }), signal({ id: "mine", kind: "text" })]);
  assert.deepEqual([prop(moved, "back").area, prop(moved, "mine").area], ["chat", "world"]);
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

test("the page stays within 1,000 lines", () => {
  const root = fileURLToPath(new URL(".", import.meta.url));
  const lines = readdirSync(root, { recursive: true })
    .map(String)
    .filter((name) => !name.endsWith(".test.mjs") && statSync(root + name).isFile())
    .reduce((sum, name) => sum + readFileSync(root + name, "utf8").split("\n").length, 0);
  assert.ok(lines <= 1000, `${lines} lines`);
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
