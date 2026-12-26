// @ts-check
// Large words in the middle for something that has just happened. They go by themselves, while the fact stays on stage.
import { show } from "../../facts.js";

/** As long as `moment-out` in moment.css. */
const LEAVE_MS = 500;
const SHOWN_MS = 6000;
/** More would come so late that they are no news. The newest stay. */
const WAITING = 3;

/** What is worth it. The title also tells whether it is news. @param {string} of @param {unknown} title @param {unknown} [text] */
const moment = (of, title, text) => (title ? [{ kind: "moment", props: { of, title: String(title), text: String(text ?? "") } }] : []);

/** @type {import("../../facts.js").Table} */
const FACTS = {
  raid: ({ viewers }) => moment("raid", viewers && `+${viewers}`),
  vote: ({ state, question, answers }) => (state === "done" ? moment("vote", answers.find((/** @type {any} */ one) => one.won)?.text, question) : []),
  // A report follows the first line, and nobody reads one in a few seconds.
  job: ({ state, who, what }) => (state === "done" ? moment("job", who, String(what ?? "").trim().split("\n")[0]) : []),
};

/** The page calls this for every change on the stage. @param {HTMLElement} el @param {Record<string, any>} props */
function draw(el, { of, title, text }) {
  if (!el.firstChild) el.append(...["b", "p"].map((tag) => document.createElement(tag)));
  el.dataset.of = of;
  const [large, small] = el.children;
  large.textContent = title;
  small.textContent = text;
  // The stylesheet makes a long title smaller.
  el.style.setProperty("--letters", String([...title].length));
}

export const kinds = { moment: { default: draw, LEAVE_MS } };

/** They wait in turn. @returns {import("../../facts.js").Look} */
export default function look() {
  /** The title of each fact at the last look, or nothing if it was not worth it yet. @type {Map<string, string | undefined>} */
  let known = new Map();
  /** @type {string[]} */
  let waiting = [];
  /** @type {{ id: string, until: number } | undefined} */
  let current;
  /** When the one before has left. */
  let free = 0;
  return (facts, now) => {
    const all = new Map(facts.flatMap((fact) => show(FACTS, fact)).map((one) => [one.id, one]));
    for (const { id, live } of facts) {
      const title = all.get(id)?.props.title;
      // One that was here before and is worth it only now is news too. A snapshot after a lost connection brings the same titles.
      if (title && title !== known.get(id) && (live || known.has(id)) && id !== current?.id && !waiting.includes(id)) waiting.push(id);
    }
    known = new Map(facts.map(({ id }) => [id, all.get(id)?.props.title]));
    // What the hub took away is not told any more.
    waiting = waiting.filter((id) => all.has(id)).slice(-WAITING);
    if (current && (now >= current.until || !all.has(current.id))) [current, free] = [undefined, now + LEAVE_MS];
    if (!current && waiting.length && now >= free) current = { id: /** @type {string} */ (waiting.shift()), until: now + SHOWN_MS };
    const drawn = current && all.get(current.id);
    return { drawn: drawn ? [drawn] : [], until: current?.until ?? (waiting.length ? free : Infinity) };
  };
}
