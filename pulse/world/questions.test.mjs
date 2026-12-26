import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import letter, { kinds as letters, sizes as onSheet } from "./components/question-letter/question-letter.js";
import quote, { kinds as quotes, sizes as inQuote } from "./components/question-quote/question-quote.js";
import { empty, reduce } from "./reduce.js";

const BOTH = [["question-letter", letter, letters.sheet, onSheet], ["question-quote", quote, quotes.quote, inQuote]];
const ASKED = { title: "Tiny-Cloud asked", text: "a house or a bridge?", note: "thinking", about: "m1" };

/** What the page has after these signals. */
function facts(...said) {
  const state = said.reduce((now, [topic, body]) => reduce(now, { t: "signal", topic, body }, 0), empty());
  return [...state.props.values()];
}
const put = (props) => ["stage.put", { id: "q", kind: "question", props }];

/** An element that keeps what is drawn on it. */
function element(t) {
  const el = (tag) => ({ tag, dataset: {}, marks: new Set(), children: [], textContent: "", style: { setProperty(name, value) { this[name] = value; } },
    get firstChild() { return this.children[0]; }, append(...more) { this.children.push(...more); },
    toggleAttribute(name, on) { this.marks[on ? "add" : "delete"](name); } });
  globalThis.document = { createElement: el };
  t.after(() => { delete globalThis.document; });
  return el("div");
}
const words = (el) => Object.fromEntries(el.children.map(({ tag, textContent }) => [tag, textContent]));

for (const [name, make, kind, sizes] of BOTH) {
  test(`${name} is there as long as the question, and changes nothing by itself`, () => {
    const look = make();
    const { drawn, until } = look(facts(put(ASKED)), 0);
    assert.deepEqual([drawn.length, until, drawn[0].props.text], [1, Infinity, ASKED.text]);
    assert.deepEqual(look(facts(put(ASKED), ["stage.remove", { id: "q" }]), 0).drawn, []);
  });

  test(`${name} shows who asks, what, and what is thought, only as text and in the same elements`, (t) => {
    const el = element(t), draw = (props) => kind.default(el, make()(facts(put(props)), 0).drawn[0].props);
    draw({ ...ASKED, text: "<img>" });
    const before = [...el.children];
    assert.deepEqual([words(el).b, words(el).p, words(el).small], ["Tiny-Cloud asked", "<img>", "thinking"]);
    draw({ ...ASKED, note: null });
    assert.deepEqual([words(el).p, words(el).small], [ASKED.text, ""]);
    assert.ok(el.children.every((one, i) => one === before[i]) && !el.marks.has("data-shut"));
  });

  test(`${name} forgets a question that a moderator removed`, (t) => {
    const el = element(t);
    // As desk.rs says it: first without words, and then the prop goes.
    const states = [[put(ASKED)], [put(ASKED), put({ title: "", text: "", note: null })]];
    for (const said of states) kind.default(el, make()(facts(...said), 0).drawn[0].props);
    assert.deepEqual([words(el).b, words(el).p, words(el).small], ["", "", ""]);
    assert.ok(el.marks.has("data-shut"));
  });

  test(`${name} hides every word at once while it leaves, for longer than its paper or mark takes`, () => {
    const css = readFileSync(new URL(`./components/${name}/${name}.css`, import.meta.url), "utf8");
    const rule = css.split("\n").find((line) => line.includes("data-leaving") && line.includes("visibility: hidden"));
    for (const tag of ["b", "p", "small"]) assert.match(rule, new RegExp(`:is\\([^)]*\\b${tag}\\b[^)]*\\) \\{`));
    assert.match(rule, /animation: none/);
    // A transition would let the words stay for its time.
    assert.ok(!/transition: (all|visibility)/.test(css));
    assert.ok(kind.LEAVE_MS >= 350 && kind.LEAVE_MS < 1000);
  });

  test(`${name} makes room for a text of any length`, () => {
    assert.deepEqual(sizes(""), { letters: 1, lines: 1 });
    const lines = [5, 40, 90, 200, 500].map((n) => sizes("a".repeat(n)).lines);
    assert.deepEqual(lines, [...lines].sort((a, b) => a - b));
    assert.ok(lines[0] === 1 && lines[4] >= 9 && lines[4] <= 11, `${lines}`);
    assert.equal(sizes("日本").letters, 4);
  });

  test(`${name} takes a question that says nothing`, (t) => {
    const el = element(t);
    kind.default(el, make()(facts(put({})), 0).drawn[0].props);
    assert.deepEqual(words(el).p, "");
  });
}
