// @ts-check
// A raid as a band. It unrolls from left to right, tells how many came, and rolls up again by itself, while the fact
// stays on stage. The motion is in raid-banner.css.
import { from } from "../../facts.js";

/** As long as `raid-banner-shut` in raid-banner.css. */
const LEAVE_MS = 900;
const SHOWN_MS = 6500;

/** The page calls this for every change on the stage. @param {HTMLElement} el @param {Record<string, any>} props */
function banner(el, { viewers }) {
  if (!el.firstChild) {
    const [band, roll] = ["div", "i"].map((tag) => document.createElement(tag));
    band.append(document.createElement("b"));
    el.append(band, roll);
  }
  const text = `+${viewers}`;
  /** @type {Element} */ (el.children[0].children[0]).textContent = text;
  el.style.setProperty("--letters", String(text.length));
}

export const kinds = { banner: { default: banner, LEAVE_MS } };

const raid = from({ raid: ({ viewers }) => (viewers > 0 ? [{ kind: "banner", props: { viewers: Math.floor(viewers) } }] : []) })();

/** Only the newest is told. @returns {import("../../facts.js").Look} */
export default function look() {
  /** How many came with each raid at the last look. @type {Map<string, number>} */
  let known = new Map();
  let id = "", until = 0;
  return (facts, now) => {
    const { drawn } = raid(facts, now);
    for (const one of drawn) {
      const before = known.get(one.id);
      // A snapshot after a lost connection brings the same numbers, and one from before this page is no news.
      if (one.props.viewers !== before && (one.live || before !== undefined)) [id, until] = [one.id, now + SHOWN_MS];
    }
    known = new Map(drawn.map((one) => [one.id, one.props.viewers]));
    const current = now < until ? drawn.filter((one) => one.id === id) : [];
    return { drawn: current, until: current.length ? until : Infinity };
  };
}
