// A job that is away. It is packed and slides along the line to the place in `on`, and a tag stays there until it comes back as
// something else. Without the place it is the card that it was.
import { animate, place, width } from "../../kit.js";
import card from "./card.js";

export const LEAVE_MS = 900;
const SLIDES_MS = 850, WEIGHT = 260;
/** How far left of the end of the line it is packed, which is the middle of the cards. */
const FROM = 28;
const PARCEL = `<path d="M-1.2 1 L0 -0.2 L1.2 1" fill="none" stroke="var(--under)" stroke-width="0.35"/>
  <rect x="-2.6" y="1" width="5.2" height="4.2" rx="0.3" fill="#d9a766" stroke="#3a2712" stroke-width="0.35"/><path d="M0 1 V5.2 M-2.6 2.6 H2.6" stroke="#3a2712" stroke-width="0.35"/>`;
/** The note that each tag last had. @type {WeakMap<HTMLElement, string>} */
const notes = new WeakMap();

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function tag(el, props) {
  const fresh = !el.firstChild, note = String(props.note ?? "");
  card(el, props);
  el.classList.add("card");
  if (fresh) {
    el.insertAdjacentHTML("beforeend", `<i></i><svg viewBox="0 0 100 100">${PARCEL}</svg>`);
    travel(el, String(props.on));
  }
  const there = Boolean(place(String(props.on)));
  el.toggleAttribute("data-bolted", there);
  /** @type {HTMLElement} */ (el.querySelector("i")).style.width = props.used == null ? "0" : `${Math.round(props.used * 100)}%`;
  // What it does now is news, so the tag swings.
  if (!fresh && there && notes.get(el) !== note) el.animate([{ rotate: "0deg" }, { rotate: "2.4deg" }, { rotate: "-1.6deg" }, { rotate: "0.7deg" }, { rotate: "0deg" }], 900);
  notes.set(el, note);
}

/** Sends the parcel out over the pole when the job leaves, and back when it has become something else. On a page that was
 * opened later it is away already. @param {HTMLElement} el @param {string} on */
function travel(el, on) {
  const parcel = /** @type {any} */ (el.querySelector("svg"));
  let start = "live" in el.dataset ? 0 : -Infinity, back = false;
  animate(el, (_, now) => {
    if (!back && el.dataset.leaving) [back, start] = [true, 0];
    start ||= now;
    const k = Math.min(1, (now - start) / SLIDES_MS), line = place("line"), tie = place(on)?.at(0);
    const slides = Boolean(line && tie && k < 1);
    el.toggleAttribute("data-packed", slides || back);
    parcel.style.display = slides ? "" : "none";
    if (!line || !tie || !slides) {
      line?.free(parcel);
      return false;
    }
    const near = Math.max(line.ends()[0] + 3, tie[0] - FROM), far = width() + 4, eased = k * k * (3 - 2 * k);
    const x = back ? far + (near - far) * eased : near + (far - near) * eased, held = x < tie[0];
    if (held) line.hold(parcel, x, WEIGHT);
    else line.free(parcel);
    parcel.style.transform = `translate(calc(${x.toFixed(2)} * var(--u)), calc(${(held ? line.at(x)[1] : tie[1]).toFixed(2)} * var(--u)))`;
    return true;
  });
}
