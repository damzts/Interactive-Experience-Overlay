// @ts-check
// The rhythm of chat. Each bar is a few seconds, as high as messages came in them, and the newest is at the right.

/** So many bars, each so long. */
export const BARS = 24, BAR_MS = 3000;
/** So many messages fill half of the height. Each further one adds less, so one message is seen, a raid fits, and no bar ever changes
 * because of another. */
const HALF = 3;

/** @param {HTMLElement} el @param {Record<string, any>} props */
function beat(el, { turn, bars }) {
  // One more than is seen: it has sunk at the left edge, and comes back at the right.
  while (el.children.length <= BARS) el.append(document.createElement("i"));
  el.style.setProperty("--bars", String(BARS));
  for (const [i, bar] of /** @type {HTMLElement[]} */ ([...el.children]).entries()) {
    const age = (((turn - i) % (BARS + 1)) + BARS + 1) % (BARS + 1);
    bar.toggleAttribute("data-newest", age === 0);
    bar.style.setProperty("--at", String(BARS - age));
    bar.style.setProperty("--high", (bars[age] ?? 0).toFixed(3));
  }
}

export const kinds = { beat: { default: beat, LEAVE_MS: 300 } };

/** @returns {import("../../facts.js").Look} */
export default () => {
  /** Of each bar, the newest first. @type {number[]} */
  let counts = Array(BARS).fill(0);
  let heard = NaN, turn = 0, since = 0;
  return (facts, now) => {
    const crowd = facts.findLast(({ kind }) => kind === "crowd");
    for (; counts.some(Boolean) && now - since >= BAR_MS; turn++, since += BAR_MS) counts = [0, ...counts.slice(0, -1)];
    // Time stands still in a silence, so the next message has a whole bar.
    if (!counts.some(Boolean)) since = now;
    const messages = Number(crowd?.props.messages ?? NaN);
    if (messages > heard) counts[0] += messages - heard;
    heard = messages;
    if (!crowd) return { drawn: [], until: Infinity };
    const bars = counts.map((count) => count / (count + HALF));
    return { drawn: [{ id: "beat", kind: "beat", z: 0, props: { turn, bars } }], until: counts.some(Boolean) ? since + BAR_MS : Infinity };
  };
};
