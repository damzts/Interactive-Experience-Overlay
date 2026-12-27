import assert from "node:assert/strict";
import { test } from "node:test";
import tabLook, { kinds as tabKinds } from "./components/hint-tab/hint-tab.js";
import typeLook, { kinds as typeKinds } from "./components/hint-type/hint-type.js";
import { letters } from "./components/hint-type/typed.js";
import { wake } from "./kit.js";

const notice = (title, text, soon = false, id = "a") => ({ id, kind: "notice", props: { title, text, soon }, live: true });

/** Elements and frames, as far as the two need them. `lines` is how high the words are, and the box is 2 high. */
function browser(t, lines = 1) {
  const frames = [], now = { ms: performance.now() };
  const el = (tag) => {
    const one = { tag, dataset: {}, children: [], own: "", isConnected: true, clientHeight: 2, offsetHeight: lines, style: { setProperty(name, value) { this[name] = value; } },
      get firstChild() { return this.children[0]; }, get firstElementChild() { return this.children[0]; },
      append(...more) { this.children.push(...more); }, attrs: new Set(),
      toggleAttribute(name, on) { this.attrs[on ? "add" : "delete"](name); }, querySelector: () => null,
      getBoundingClientRect: () => ({ top: 0 }),
      get textContent() { return this.own + this.children.map((child) => child.textContent).join(""); }, set textContent(text) { this.own = text; } };
    return one;
  };
  const before = { document: globalThis.document, ResizeObserver: globalThis.ResizeObserver, getComputedStyle: globalThis.getComputedStyle, requestAnimationFrame: globalThis.requestAnimationFrame };
  Object.assign(globalThis, { document: { createElement: el }, ResizeObserver: class { observe() {} }, getComputedStyle: () => ({ lineHeight: "1" }), requestAnimationFrame: (f) => frames.push(f) });
  t.after(() => Object.assign(globalThis, before));
  /** So many frames were drawn before all was still. */
  const run = (most = 5000) => { for (let i = 0; i < most; i++) { const f = frames.shift(); if (!f) return i; f((now.ms += 16)); } return Infinity; };
  return { el, run };
}
/** What is typed, without what is not seen yet. */
const seen = (box) => box.firstElementChild.children.filter((_, i) => i % 2 === 0).map(({ textContent }) => textContent);

for (const [name, look, kinds] of [["hint-tab", tabLook, tabKinds], ["hint-type", typeLook, typeKinds]]) {
  test(`${name}: a hint is one thing with its words, the newest wins, and one that will not wait has another tone`, () => {
    const at = (...facts) => look()(facts, 0);
    assert.deepEqual(at().drawn, []);
    const { drawn: [one], until } = at(notice("You can", "call Ene"));
    assert.deepEqual([one.props.title, one.props.text, one.props.tone, until], ["You can", "call Ene", "working", Infinity]);
    assert.ok(kinds[one.kind].LEAVE_MS > 0);
    const two = at(notice("Old", "x"), notice("Soon", "y", true, "b")).drawn;
    assert.deepEqual(two.map(({ id, props }) => [id, props.title, props.tone]), [["hint", "Soon", "asks"]]);
  });

  test(`${name}: words of others are only text, and a fact without words stops nothing`, (t) => {
    const { el, run } = browser(t), box = el("div"), draw = Object.values(kinds)[0].default;
    draw(box, { title: "<img>", text: "<b>", tone: "asks" });
    run();
    assert.match(box.textContent, /<img><b>/);
    assert.ok(!("innerHTML" in box));
    const [{ props }] = look()([{ id: "a", kind: "notice", props: {} }], 0).drawn;
    draw(el("div"), props);
    run();
  });
}

test("the tab makes long words smaller, down to a limit, and then they go by", (t) => {
  const { el } = browser(t, 5), box = el("div");
  tabKinds.tab.default(box, { title: "a", text: "b", tone: "working" });
  const part = box.children[1];
  assert.deepEqual([part.style.fontSize, part.style["--more"], part.style["--seconds"], part.attrs.has("data-long")], ["0.66em", "-3px", "6.0s", true]);
});

test("a letter is what a reader takes for one", () => {
  assert.deepEqual(letters("n\u0303é👩‍👩‍👧🇪🇸"), ["n\u0303", "é", "👩‍👩‍👧", "🇪🇸"]);
});

test("it is typed letter by letter, stands without a frame, and is deleted when it leaves", (t) => {
  const { el, run } = browser(t), box = el("div");
  box.dataset.live = "";
  typeKinds.typed.default(box, { title: "You can", text: "wave 👩‍👩‍👧", tone: "working" });
  assert.deepEqual(seen(box), ["", ""]);
  run(12);
  const [title, text] = seen(box);
  assert.ok(title && "You can".startsWith(title) && !text, `${title} ${text}`);
  assert.equal(box.textContent, "You canwave 👩‍👩‍👧", "all is there, so that no line breaks anew");
  assert.ok(run() < 5000);
  assert.deepEqual(seen(box), ["You can", "wave 👩‍👩‍👧"]);
  assert.ok(box.attrs.has("data-stands"));
  assert.equal(run(), 0);
  box.dataset.leaving = "";
  wake();
  run(12);
  assert.ok(seen(box).join("").length < 12, "it is being deleted");
  assert.ok(run() < 60);
  assert.deepEqual(seen(box), ["", ""]);
});

test("a page that was opened later shows all at once, and of a new text only the rest is typed", (t) => {
  const { el, run } = browser(t), box = el("div");
  const say = (text) => typeKinds.typed.default(box, { title: "Vote", text, tone: "asks" });
  say("in 3 minutes");
  assert.deepEqual(seen(box), ["Vote", "in 3 minutes"]);
  say("in 2 minutes");
  assert.deepEqual(seen(box), ["Vote", "in "]);
  wake();
  assert.ok(run() < 5000);
  assert.deepEqual(seen(box), ["Vote", "in 2 minutes"]);
});
