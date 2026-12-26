// The street: { subs, follows, raids, jobs, votes }. All that can ever be there is drawn once, and the counts say what is seen. What
// comes while the page is open comes on with a short motion, and then it is still.
import { fit } from "./fit.js";
import { drawing } from "./houses.js";
import { layout, plan } from "./plan.js";

/** Between two things that come at once, and the longest that the last one waits. */
const EACH_S = 0.12, LAST_S = 2.4;

/** @typedef {{ counts: Record<string, unknown>, street: ReturnType<typeof layout>, things: HTMLElement[] }} Street */
/** @type {WeakMap<HTMLElement, Street>} */
const streets = new WeakMap();

/** @param {HTMLElement} el @param {Record<string, unknown>} counts */
export default function skyline(el, counts) {
  const known = streets.get(el);
  if (known) {
    if (known.counts === counts) return;
    known.counts = counts;
    return show(known, true);
  }
  const one = /** @type {Street} */ ({ counts });
  streets.set(el, one);
  fit(el, (svg, width) => {
    one.street = layout(width);
    svg.innerHTML = drawing(one.street, width);
    one.things = [...svg.querySelectorAll("[data-id]")].map((thing) => /** @type {HTMLElement} */ (thing));
    show(one, false);
  });
}

/** @param {Street} one @param {boolean} comes */
function show({ counts, street, things }, comes) {
  const there = plan(counts, street);
  const news = things.filter((thing) => there.has(String(thing.dataset.id)) !== "on" in thing.dataset);
  news.forEach((thing, i) => {
    const on = there.has(String(thing.dataset.id));
    thing.toggleAttribute("data-on", on);
    thing.toggleAttribute("data-new", on && comes);
    thing.style.setProperty("--late", `${on && comes ? Math.min(i * EACH_S, (LAST_S * i) / news.length).toFixed(2) : 0}s`);
  });
}
