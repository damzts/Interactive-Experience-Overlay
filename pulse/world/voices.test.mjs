import assert from "node:assert/strict";
import { test } from "node:test";
import ringLook, { kinds as ofRing } from "./components/voice-ring/voice-ring.js";
import waveLook, { kinds as ofWave } from "./components/voice-wave/voice-wave.js";
import { dress } from "./facts.js";
import { place, voice, wake } from "./kit.js";

const BOTH = [["wave", waveLook, ofWave, 3], ["ring", ringLook, ofRing, 5]];
const who = (id) => ({ id, name: id, cast: ["a", "b"] });
const says = (props) => [{ id: "caption", kind: "caption", live: true, props: { by: "persona", text: "Hello there, everybody", tone: "reply", ...props } }];

test("what a persona says is its voice in its colour, and the words are not shown", (t) => {
  t.after(() => dress({}));
  dress({ b: { color: "red" } });
  for (const [name, make] of BOTH) {
    const { drawn, until } = make()(says({ who: who("b") }), 0);
    assert.equal(until, Infinity);
    assert.deepEqual(drawn.map(({ id, kind }) => [id, kind]), [[name, name], ["voice", "voice"]]);
    assert.deepEqual(drawn[0].props, { nth: 1, color: "red" });
    assert.equal(drawn[1].props.on, `voice-${name}`);
  }
});

test("the host is not heard here, and nonsense stops nothing", () => {
  for (const [, make] of BOTH) {
    assert.deepEqual(make()(says({ by: "host", past: false }), 0).drawn, []);
    assert.deepEqual(make()([], 0).drawn, []);
    assert.equal(make()(says({ who: null, text: undefined }), 0).drawn.length, 2);
  }
});

/** The browser's frames, called by hand, and an element with so many shapes in it. */
function browser(t) {
  const frames = [], before = globalThis.requestAnimationFrame, now = { ms: performance.now() };
  Object.assign(globalThis, { innerWidth: 1920, innerHeight: 1080, requestAnimationFrame: (f) => frames.push(f), document: { getElementById: () => null } });
  t.after(() => { globalThis.requestAnimationFrame = before; delete globalThis.document; });
  const shape = () => ({ setAttribute(name, value) { this[name] = value; } });
  const el = (shapes, data = {}) => {
    const all = Array.from({ length: shapes }, shape);
    return { isConnected: true, dataset: data, firstChild: null, all, heard: false, style: { setProperty() {}, removeProperty() {} },
      set innerHTML(_) { this.firstChild = all[0]; }, querySelectorAll: (tag) => (tag === "circle" ? all.slice(0, -1) : all), querySelector: () => all.at(-1),
      toggleAttribute(_, on) { this.heard = on; } };
  };
  const run = (most, each = () => {}) => { for (let i = 0; i < most; i++) { const f = frames.shift(); if (!f) return i; f((now.ms += 16)); each(); } return Infinity; };
  return { el, run };
}

for (const [name, , kinds, shapes] of BOTH) {
  test(`the ${name} moves while she talks, stays in its picture, comes to rest, and then draws no frame`, (t) => {
    const { el, run } = browser(t), one = el(shapes), speaker = el(1, { live: "" });
    kinds[name].default(one, { nth: 0 });
    assert.ok(run(9) <= 2, "nobody talks");
    assert.equal(one.heard, false);
    const seen = new Set();
    kinds.voice.default(speaker, { on: `voice-${name}`, text: "Hello there, everybody" });
    let heard = 0;
    const frames = run(3000, () => {
      heard += one.heard;
      seen.add(one.all.at(-1).d);
      const most = name === "wave" ? [400, 40] : [100, 100];
      for (const { d, r } of one.all) {
        for (const [, x, y] of (d ?? "").matchAll(/(-?[\d.]+) (-?[\d.]+)/g)) assert.ok(Math.abs(x) <= most[0] && Math.abs(y) <= most[1], `${x} ${y}`);
        assert.ok(!(r > 100), `${r}`);
      }
    });
    assert.ok(frames < 3000, "it never rests");
    assert.ok(heard > 50 && seen.size > 50, `${heard} ${seen.size}`);
    assert.equal(one.heard, false);
    assert.equal(voice.from, null, "nothing listens any more");
    // One that was said before the page was opened is over.
    const late = el(1);
    kinds.voice.default(late, { on: `voice-${name}`, text: "Hello" });
    run(3000);
    assert.equal(one.heard, false);
    one.dataset.leaving = "";
    assert.equal(place(`voice-${name}`), undefined);
    [one, speaker, late].forEach((gone) => { gone.isConnected = false; });
    wake();
    run(9);
  });
}
