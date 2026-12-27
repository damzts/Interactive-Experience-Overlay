// @ts-check
// A field of tiles. Each message lights the next one, to and fro over the rows, so a lively chat leaves a long trail.

export const COLUMNS = 12, ROWS = 6, TILES = COLUMNS * ROWS;
/** A tile gets darker in so many steps, all of them at once, so a raid costs no more than one message. */
export const STEPS = 8, STEP_MS = 4000;

/** Where the tile is that comes in this turn. Every other row goes back. @param {number} turn */
export function tileOf(turn) {
  const row = Math.floor(turn / COLUMNS), along = turn % COLUMNS;
  return row * COLUMNS + (row % 2 ? COLUMNS - 1 - along : along);
}

/** @param {HTMLElement} el @param {Record<string, any>} props */
function field(el, { lit, newest }) {
  while (el.children.length < TILES) el.append(document.createElement("i"));
  for (const [i, tile] of /** @type {HTMLElement[]} */ ([...el.children]).entries()) {
    tile.style.setProperty("--lit", String(lit[i] / STEPS));
    tile.toggleAttribute("data-newest", i === newest);
  }
  el.style.setProperty("--columns", String(COLUMNS));
  el.toggleAttribute("data-quiet", !lit.some(Boolean));
}

export const kinds = { field: { default: field, LEAVE_MS: 400 } };

/** @returns {import("../../facts.js").Look} */
export default () => {
  /** The steps that each tile has left. @type {number[]} */
  let lit = Array(TILES).fill(0);
  let heard = NaN, next = 0, since = 0;
  return (facts, now) => {
    const crowd = facts.findLast(({ kind }) => kind === "crowd");
    for (; lit.some(Boolean) && now - since >= STEP_MS; since += STEP_MS) lit = lit.map((left) => Math.max(0, left - 1));
    // Time stands still in a silence, so the next message has a whole step.
    if (!lit.some(Boolean)) since = now;
    const messages = Number(crowd?.props.messages ?? NaN);
    if (messages > heard) {
      lit = [...lit];
      const more = Math.min(messages - heard, TILES);
      for (let i = 0; i < more; i++, next = (next + 1) % TILES) lit[tileOf(next)] = STEPS;
    }
    heard = messages;
    if (!crowd) return { drawn: [], until: Infinity };
    const alive = lit.some(Boolean), newest = alive ? tileOf((next + TILES - 1) % TILES) : -1;
    return { drawn: [{ id: "field", kind: "field", z: 0, props: { lit, newest } }], until: alive ? since + STEP_MS : Infinity };
  };
};
