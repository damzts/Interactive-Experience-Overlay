import assert from "node:assert/strict";
import { test } from "node:test";
import { alone, styleOf, viewOf } from "./layout.js";

const pie = { name: "vote-pie", size: { width: 17, height: 36 }, scales: true };
const chat = { name: "chat", size: { width: 56, height: 66 }, scales: false };
const wires = { name: "wires", size: null, scales: true };

/** The unit in pixels, on a canvas of this size. */
function unit(style, wide, high) {
  const js = style["--u"].replace("calc", "").replaceAll("min(", "Math.min(").replace(/([\d.]+)vw/g, (_, n) => (n * wide) / 100)
    .replace(/([\d.]+)vh/g, (_, n) => (n * high) / 100).replace(/([\d.]+)vmin/g, (_, n) => (n * Math.min(wide, high)) / 100);
  return Function(`return ${js}`)();
}
const near = (a, b) => assert.ok(Math.abs(a - b) < 0.01, `${a} is not ${b}`);

test("the plain address is the first view, and a name that is not there is none", () => {
  const layout = { views: [{ name: "wide" }, { name: "phone" }] };
  assert.equal(viewOf(layout, null).name, "wide");
  assert.equal(viewOf(layout, "phone").name, "phone");
  assert.equal(viewOf(layout, "nope"), undefined);
  assert.equal(viewOf({ views: [] }, null), undefined);
});

test("in its own size on a wide canvas the unit is a hundredth of the height, and it grows with the box", () => {
  const own = { x: 3, y: 4, width: 17, height: 36 };
  near(unit(styleOf(pie, { at: own, text: 1 }), 1920, 1080), 10.8);
  near(unit(styleOf(pie, { at: { ...own, width: 34, height: 72 }, text: 1 }), 1920, 1080), 21.6);
  near(unit(styleOf(pie, { at: { ...own, width: 34 }, text: 1 }), 1920, 1080), 10.8);
  near(unit(styleOf(pie, { at: own, text: 1.5 }), 1920, 1080), 16.2);
  assert.deepEqual([styleOf(pie, { at: own, text: 1 }).left, styleOf(pie, { at: own, text: 1 }).height], ["3%", "36%"]);
});

test("in any box all that it needs in its own size has room", () => {
  for (const [wide, high] of [[1920, 1080], [1080, 1920], [1000, 1000]]) {
    for (const [width, height] of [[10, 80], [90, 8], [40, 40]]) {
      const u = unit(styleOf(pie, { at: { x: 0, y: 0, width, height }, text: 1 }), wide, high);
      assert.ok(u * 17 * (192 / 108) <= (wide * width) / 100 + 0.01 && u * 36 <= (high * height) / 100 + 0.01);
    }
  }
});

test("what does not scale has the same letters in every box and on every canvas", () => {
  for (const [wide, high] of [[1920, 1080], [1080, 1920]]) {
    for (const height of [10, 90]) near(unit(styleOf(chat, { at: { x: 0, y: 0, width: 50, height }, text: 1 }), wide, high), 10.8);
  }
});

test("alone on a page of its own size it looks as on the canvas", () => {
  for (const one of [pie, chat]) {
    const { components: [placed], sound } = alone(one);
    near(unit(styleOf(one, placed, true), 19.2 * one.size.width, 10.8 * one.size.height), 10.8);
    assert.equal(sound, false);
  }
  assert.equal(alone({ ...pie, name: "persona" }).sound, true, "that is where voices come from");
});

test("what fills the canvas has no place", () => {
  assert.ok(Object.values(styleOf(wires, alone(wires).components[0])).every((value) => value === ""));
});
