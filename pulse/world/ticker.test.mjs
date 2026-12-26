import assert from "node:assert/strict";
import { test } from "node:test";
import ticker from "./components/ticker/ticker.js";
import line from "./components/ticker/line.js";

const fact = (id, kind, props) => ({ id, kind, props, live: true });
const items = (...facts) => ticker()(facts, 0).drawn.flatMap(({ props }) => props.items);
const answers = [{ call: "!1", text: "a", count: 3, won: true }, { call: "!2", text: "b", count: 1, won: false }];

test("all that goes on is on one line, in the order in which it came", () => {
  const all = items(fact("r", "raid", { viewers: 9 }), fact("j", "job", { who: "R", what: "w", state: "failed" }), fact("n", "now", { text: "t" }));
  assert.deepEqual(all.map(({ id, mark, title, text }) => [id, mark, title, text]), [["r", "»", "+9", undefined], ["j", "✕", "R", "w"], ["n", "●", undefined, "t"]]);
  assert.deepEqual(ticker()([fact("n", "now", { text: "" })], 0).drawn, [], "without news there is no band");
});

test("a vote tells its counts, and then its result", () => {
  const vote = { question: "Q", text: "how", answers };
  assert.equal(items(fact("v", "vote", { ...vote, state: "open" }))[0].text, "!1 a 3  ·  !2 b 1");
  assert.equal(items(fact("v", "vote", { ...vote, state: "done" }))[0].text, "how");
});

test("of many jobs the rest is a number", () => {
  const jobs = Array.from({ length: 8 }, (_, i) => fact(`j${i}`, "job", { who: `R${i}`, what: "w", state: "working" }));
  assert.deepEqual([items(...jobs).length, items(...jobs).at(-1).title], [5, "+4"]);
});

/** A page of `room` pixels, where each letter is 10 wide. */
function page(t, room) {
  const passes = [];
  const make = () => {
    const el = {
      children: [], dataset: {}, style: {}, textContent: "", isConnected: true, clientWidth: room,
      get firstElementChild() { return this.children[0]; },
      get left() { return parseFloat(this.style.marginLeft ?? 0); },
      get offsetWidth() { return this.of ? 10 * this.children.reduce((sum, { textContent }) => sum + textContent.length, 0) : this.children.reduce((sum, one) => sum + one.left + one.offsetWidth, 0); },
      get offsetLeft() { return this.left; },
      append(...all) { for (const one of all) { one.remove(); if (one.tag === "p") one.of = el; one.up = el; el.children.push(one); } },
      remove() { if (el.up) el.up.children = el.up.children.filter((one) => one !== el); },
      toggleAttribute() { el.dataset.gone = ""; },
      removeAttribute() { delete el.dataset.gone; },
      querySelectorAll: () => [],
      animate: (frames, ms) => { const pass = { frames, ms }; passes.push(pass); return pass; },
    };
    return el;
  };
  Object.assign(globalThis, {
    document: { createElement: (tag) => Object.assign(make(), { tag }) }, ResizeObserver: class { observe() {} }, getComputedStyle: () => ({ fontSize: "10px" }),
  });
  t.after(() => { for (const name of ["document", "ResizeObserver", "getComputedStyle"]) delete globalThis[name]; });
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const [el, view, track] = [make(), make(), make()];
  view.children = [track];
  el.children = [view];
  const say = (...all) => line(el, { items: all.map(([id, text]) => ({ id, mark: "", text, tone: "done" })) });
  return { say, passes, track, ids: () => track.children.map(({ dataset }) => dataset.id), words: () => track.children.map(({ children }) => children[2].textContent) };
}

test("what fits stands still, also when it is told again", (t) => {
  const { say, passes, ids } = page(t, 100);
  say(["a", "12345"]);
  say(["a", "12345"], ["b", "12345"]);
  assert.deepEqual([ids(), passes.length], [["a", "b"], 0]);
});

test("news while the line moves neither starts it over nor changes what passes", (t) => {
  const { say, passes, ids, words, track } = page(t, 100);
  say(["a", "123456"], ["b", "123456"]);
  assert.deepEqual([passes.length, passes[0].frames[1].translate, passes[0].ms], [1, "-60px", 2000]);
  say(["a", "1"], ["b", "123456"], ["c", "1"]);
  assert.deepEqual([passes.length, ids(), words()[0]], [1, ["a", "b", "c"], "123456"]);
  passes[0].onfinish();
  assert.deepEqual([ids(), words()], [["b", "c", "a"], ["123456", "1", "1"]]);
  assert.equal(passes.length, 1, "now it fits");
  assert.equal(track.children[2].style.marginLeft, "0", "and nothing is far from the others");
});

test("an item comes in again at the right edge, not in the middle", (t) => {
  const { say, passes, track } = page(t, 100);
  say(["a", "123456"], ["b", "123456"]);
  passes[0].onfinish();
  assert.deepEqual([passes.length, track.children[1].style.marginLeft], [2, "40px"]);
});

test("one that has gone makes room, and one that comes back in that time is there once", (t) => {
  const { say, ids } = page(t, 100);
  say(["a", "12"], ["b", "12"]);
  say(["b", "12"]);
  say(["a", "12"], ["b", "12"]);
  t.mock.timers.tick(500);
  assert.deepEqual(ids(), ["b", "a"]);
  say(["b", "12"]);
  t.mock.timers.tick(500);
  assert.deepEqual(ids(), ["b"]);
});
