import assert from "node:assert/strict";
import { test } from "node:test";
import banner, { kinds as onBanner } from "./components/raid-banner/raid-banner.js";
import count, { counted, kinds as onCount } from "./components/raid-count/raid-count.js";
import { empty, reduce } from "./reduce.js";

const raid = (viewers) => ({ kind: "raid", props: { viewers } });

/** The page with only this component. It says how many viewers are told. */
function page(make) {
  const look = make();
  let state = empty(), last;
  const at = (now) => {
    last = look([...state.props.values()], now);
    assert.ok(last.drawn.length <= 1, "one at a time");
    assert.ok(last.until > now, "the page would draw without end");
    return last.drawn[0]?.props.viewers;
  };
  const hear = (now, frame) => { state = reduce(state, frame, now); return at(now); };
  return {
    at,
    put: (now, id, fact) => hear(now, { t: "signal", topic: "stage.put", body: { id, ...fact } }),
    remove: (now, id) => hear(now, { t: "signal", topic: "stage.remove", body: { id } }),
    snapshot: (now, facts) => hear(now, { t: "stage", props: Object.entries(facts).map(([id, fact]) => ({ id, ...fact })) }),
    get until() { return last.until; },
  };
}

for (const [name, make] of Object.entries({ "raid-count": count, "raid-banner": banner })) {
  test(`${name} is over by itself while the fact stays, and other signals change nothing`, () => {
    const one = page(make);
    assert.equal(one.put(1000, "a", raid(40)), 40);
    const { until } = one;
    assert.equal(one.put(2000, "b", { kind: "crowd", props: { messages: 1 } }), 40);
    assert.equal(one.put(2500, "a", raid(40)), 40);
    assert.equal(one.until, until);
    assert.equal(one.at(until), undefined);
    assert.equal(one.until, Infinity);
  });

  test(`${name} is not played for a raid from before the page, nor again after a lost connection`, () => {
    const one = page(make);
    assert.equal(one.snapshot(0, { a: raid(40) }), undefined);
    assert.equal(one.put(10, "b", raid(7)), 7);
    const { until } = one;
    assert.equal(one.snapshot(1000, { a: raid(40), b: raid(7) }), 7);
    assert.equal(one.until, until);
    assert.equal(one.at(until), undefined);
    assert.equal(one.snapshot(20_000, { a: raid(40), b: raid(7) }), undefined);
  });

  test(`${name} tells the newest raid, one that grew too, and goes with its fact`, () => {
    const one = page(make);
    one.put(0, "a", raid(40));
    assert.equal(one.put(1000, "b", raid(7)), 7);
    assert.equal(one.put(2000, "b", raid(9)), 9);
    assert.equal(one.remove(2500, "b"), undefined);
    assert.equal(one.until, Infinity);
  });

  test(`${name} shows nothing for nonsense`, () => {
    const one = page(make);
    for (const [i, viewers] of [0, -3, "many", null, undefined, NaN].entries()) assert.equal(one.put(i, `r${i}`, raid(viewers)), undefined);
    assert.equal(one.put(9, "ok", raid(3)), 3);
  });
}

test("the number only goes up, and ends at all of them, however many there are", () => {
  for (const [viewers, points] of [[1, 1], [2, 2], [42, 42], [90_000, 60]]) {
    const way = Array.from({ length: 300 }, (_, i) => counted(0, viewers, points, i * 16));
    assert.deepEqual([way[0], way.at(-1)], [0, viewers]);
    assert.ok(way.every((n, i) => !i || n >= way[i - 1]));
  }
  assert.equal(counted(40, 45, 5, 0), 40, "one that grew counts on");
});

/** Just enough of a page to draw on, with frames that are called by hand. */
function browser(t) {
  const frames = [], before = globalThis.requestAnimationFrame;
  const el = () => ({ dataset: {}, children: [], textContent: "", isConnected: true, attributes: {}, style: { setProperty(name, value) { this[name] = value; } },
    get firstChild() { return this.children[0]; }, append(...more) { this.children.push(...more); }, toggleAttribute(name, on) { this.attributes[name] = on; } });
  globalThis.document = { createElement: el };
  globalThis.requestAnimationFrame = (f) => frames.push(f);
  t.after(() => { delete globalThis.document; globalThis.requestAnimationFrame = before; });
  let ms = performance.now();
  return { el, run: () => { for (let i = 0; i < 1000; i++) { const f = frames.shift(); if (!f) return i; f((ms += 16)); } return Infinity; } };
}

test("a point comes for each viewer up to a limit, and once all are there no frame is drawn", (t) => {
  const { el, run } = browser(t), draw = onCount.raiders.default;
  const small = el(), large = el();
  draw(small, { viewers: 5 });
  draw(large, { viewers: 90_000 });
  assert.ok(run() < 250);
  assert.deepEqual([small, large].map(({ children: [field, number] }) => [field.children.length, number.textContent]), [[5, "5"], [60, "90000"]]);
  draw(small, { viewers: 5 });
  assert.equal(run(), 0, "the same again moves nothing");
  draw(small, { viewers: 8 });
  assert.ok(run() < 250);
  assert.deepEqual([small.children[0].children.length, small.children[1].textContent, small.attributes["data-all"]], [8, "8", true]);
});

test("the band keeps its elements, and changes only the number", (t) => {
  const { el } = browser(t), box = el(), draw = onBanner.banner.default;
  draw(box, { viewers: 7 });
  const before = [...box.children];
  draw(box, { viewers: 12 });
  assert.ok(box.children.length === 2 && box.children.every((one, i) => one === before[i]));
  assert.equal(box.children[0].children[0].textContent, "+12");
});
