// A sign of a question to chat. The question comes first, and beside it hangs a sign for each answer. Birds sit on an answer, and the
// more there are for it the lower it hangs.
import { offer } from "../kit.js";
import { beside, hang } from "../hang.js";

export const LEAVE_MS = 450;
/** How wide the question is, the widest and the narrowest answer, and what is between two. */
const ASKS = 28, MOST = 20, LEAST = 12, GAP = 1.6;
/** The room for a bird above it, and for one beside another. */
const CORD = 6.4, SEAT = 4.7;

/** Where sign `at` of `of` answers hangs. Where they do not fit side by side, the answers go below the question, in rows.
 * @param {number} at @param {number} of @param {number} from @param {number} to */
export function spot(at, of, from, to) {
  const need = ASKS + of * (LEAST + 2 + GAP), end = beside(from, to, need), room = end - from;
  if (room >= need) {
    const w = Math.min(MOST, (room - ASKS) / of - GAP), start = end - ASKS - of * (w + GAP);
    return at ? { x: start + ASKS + at * (GAP + w) - w / 2, w } : { x: start + ASKS / 2, w: ASKS };
  }
  if (!at) return { x: from + room / 2, w: room };
  const row = Math.max(1, Math.min(of, Math.floor((room + GAP) / (LEAST + GAP))));
  const w = Math.min(MOST, (room + GAP) / row - GAP), start = from + (room - row * (w + GAP) + GAP) / 2;
  return { x: start + ((at - 1) % row) * (w + GAP) + w / 2, w };
}

/** How much of the answers' own best it has, from 0 to 1. The others are looked at when it is drawn. @param {HTMLElement} el */
function share(el) {
  const counts = [...(el.parentElement?.querySelectorAll(".sign") ?? [])].map((other) => Number(/** @type {HTMLElement} */ (other).dataset.count));
  return Number(el.dataset.count) / Math.max(1, ...counts);
}

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function sign(el, props) {
  const { at = 0, of = 1, count } = props;
  if (!el.firstChild) {
    el.append(...["b", "span", "small", "strong"].map((tag) => document.createElement(tag)));
    put(el, String(props.on), at, of);
  }
  const [title, text, note, number] = el.children;
  el.dataset.tone = String(props.tone ?? "");
  el.toggleAttribute("data-answer", at > 0);
  el.dataset.count = String(count ?? 0);
  title.textContent = String(props.title ?? "");
  text.textContent = String(props.text ?? "");
  note.textContent = String(props.note ?? "");
  number.textContent = at ? String(count ?? 0) : "";
}

/** @param {HTMLElement} el @param {string} on @param {number} at @param {number} of */
function put(el, on, at, of) {
  const hung = hang(el, {
    on, cord: at ? CORD : 3, sway: at ? 1 : 0.4,
    spot: (from, to) => spot(at, of, from, to),
    low: () => (at ? 4 * share(el) : 0),
    weight: () => (at ? 180 + 420 * share(el) : 250),
  }, "live" in el.dataset);
  if (!at) return;
  /** Who sits on it, and how far from the middle. @type {Map<HTMLElement, number>} */
  const seats = new Map();
  offer(el, el.dataset.id ?? "", {
    at: hung.at,
    seat(who) {
      for (const other of seats.keys()) if (!other.isConnected) seats.delete(other);
      const most = Math.floor((hung.width() - 1) / SEAT), taken = [...seats.values()];
      for (let i = 0; i < most; i++) {
        const dx = (i - (most - 1) / 2) * SEAT;
        if (taken.includes(dx)) continue;
        seats.set(who, dx);
        return dx;
      }
      return null;
    },
    free: (who) => void seats.delete(who),
    touch: (dx) => hung.push(dx * 0.04),
  });
}
