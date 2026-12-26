// @ts-check
// The title and its time. A new title is a new line, so that it comes in. After that only the minutes change.

export const LEAVE_MS = 400;
const MINUTE = 60_000;

/** In words that are the same in English and Spanish. Nothing in the first minute. @param {number} ms */
export function lasted(ms) {
  const all = Math.floor(ms / MINUTE), [hours, minutes] = [Math.floor(all / 60), all % 60];
  return all > 0 ? [hours && `${hours} h`, minutes && `${minutes} min`].filter(Boolean).join(" ") : "";
}

/** @type {WeakMap<HTMLElement, { text: string, since: number, timer?: ReturnType<typeof setTimeout> }>} */
const shown = new WeakMap();

/** The page calls this for every change on the stage. @param {HTMLElement} el @param {{ text: any, since: any }} props */
export default function now(el, props) {
  const [text, since] = [String(props.text), Number(props.since ?? NaN)];
  const old = shown.get(el);
  if (old?.text === text && Object.is(old.since, since)) return;
  clearTimeout(old?.timer);
  /** @type {{ text: string, since: number, timer?: ReturnType<typeof setTimeout> }} */
  const mine = { text, since };
  shown.set(el, mine);
  const line = document.createElement("div");
  line.className = "card";
  const [title, time] = ["b", "small"].map((tag) => document.createElement(tag));
  title.textContent = text;
  line.append(title, time);
  el.replaceChildren(line);
  // Once a minute, when the text changes, and not again after the line is gone.
  const tick = () => {
    const ms = Date.now() - since;
    time.textContent = lasted(ms);
    if (Number.isFinite(ms)) mine.timer = setTimeout(() => el.isConnected && tick(), MINUTE - (((ms % MINUTE) + MINUTE) % MINUTE));
  };
  tick();
}
