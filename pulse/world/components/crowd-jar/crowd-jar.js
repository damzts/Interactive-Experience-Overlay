// @ts-check
// A jar. A bead falls into it for each message, and it drains faster the fuller it is, so its level is how lively chat is.

/** The beads stand in columns, every other one half a bead lower, so they lie close. */
export const COLUMNS = 9, ROWS = 6, MOST = COLUMNS * ROWS;
/** A bead stays about so long. */
export const STAYS_MS = 45_000;
/** Several at once follow each other, and all have fallen after so long. */
const POUR_MS = 900, BETWEEN_MS = 70;
/** As long as `translate` in crowd-jar.css, after which one that has drained is gone. */
const SINK_MS = 600;

/** @typedef {{ id: number, column: number }} Bead */

/** @param {HTMLElement} el @param {Record<string, any>} props */
function jar(el, { beads }) {
  const there = new Map(/** @type {HTMLElement[]} */ ([...el.children]).map((one) => [one.dataset.bead, one]));
  const fresh = beads.filter((/** @type {any} */ { id }) => !there.has(String(id))).length, between = Math.min(BETWEEN_MS, POUR_MS / fresh);
  let nth = 0;
  for (const { id, column, row } of beads) {
    let one = there.get(String(id));
    there.delete(String(id));
    if (!one) {
      one = document.createElement("i");
      one.dataset.bead = String(id);
      one.style.setProperty("--wait", `${Math.round(between * nth++)}ms`);
      one.style.setProperty("--column", String(column));
      one.toggleAttribute("data-other", id % 5 === 0);
      el.append(one);
    } else one.style.setProperty("--wait", "0ms");
    one.style.setProperty("--row", String(row));
  }
  for (const one of there.values()) {
    if ("gone" in one.dataset) continue;
    one.dataset.gone = "";
    setTimeout(() => one.remove(), SINK_MS);
  }
  el.toggleAttribute("data-quiet", !beads.length);
}

export const kinds = { jar: { default: jar, LEAVE_MS: 400 } };

/** @returns {import("../../facts.js").Look} */
export default () => {
  /** The oldest first. @type {Bead[]} */
  let beads = [];
  let heard = NaN, id = 0, since = 0;
  const high = (/** @type {number} */ column) => beads.filter((bead) => bead.column === column).length;
  /** Of the lowest columns the one farthest from the last bead, so they do not all fall in one place. */
  function add() {
    const last = beads.at(-1)?.column ?? 0, highs = Array.from({ length: COLUMNS }, (_, i) => high(i)), low = Math.min(...highs);
    const free = highs.flatMap((one, i) => (one === low ? [i] : []));
    beads.push({ id: ++id, column: free.reduce((best, one) => (Math.abs(one - last) > Math.abs(best - last) ? one : best)) });
  }
  /** The oldest of the highest columns, so the top stays level. */
  function drain() {
    const top = Math.max(...Array.from({ length: COLUMNS }, (_, i) => high(i)));
    beads.splice(beads.findIndex(({ column }) => high(column) === top), 1);
  }
  const due = () => since + STAYS_MS / beads.length;
  return (facts, now) => {
    const crowd = facts.findLast(({ kind }) => kind === "crowd");
    beads = [...beads];
    while (beads.length && now >= due()) {
      since = due();
      drain();
    }
    // Time stands still while it is empty.
    if (!beads.length) since = now;
    const messages = Number(crowd?.props.messages ?? NaN);
    if (messages > heard) {
      const more = Math.min(messages - heard, MOST);
      // A full jar still shows that one came.
      if (beads.length === MOST) drain();
      for (let i = 0; i < more && beads.length < MOST; i++) add();
    }
    heard = messages;
    if (!crowd) return { drawn: [], until: Infinity };
    /** @type {number[]} */
    const rows = Array(COLUMNS).fill(0);
    const props = { beads: beads.map((bead) => ({ ...bead, row: rows[bead.column]++ })) };
    // More beads bring the next one nearer, but it is never due at once.
    if (beads.length) since = Math.max(since, now - STAYS_MS / beads.length + 1);
    return { drawn: [{ id: "jar", kind: "jar", z: 0, props }], until: beads.length ? due() : Infinity };
  };
};
