// Her voice, which is not seen. It shakes the place `on` for as long as she talks, as loud as the clip is. A page without sound
// goes by the letters.
import { animate, place, voice, width } from "../kit.js";

/** How hard it shakes it, how fast, and how long a letter and what comes before the first one take. */
const FORCE = 2300, BEAT_MS = 23, LETTER_MS = 58, STARTS_MS = 250;
/** @type {WeakMap<HTMLElement, (said: string) => void>} */
const speakers = new WeakMap();

/** How loud a text is after so many milliseconds, or null when it is over. @param {string} said @param {number} ms */
export function guess(said, ms) {
  const letter = said.normalize("NFD").replace(/\p{M}/gu, "")[Math.floor((ms - STARTS_MS) / LETTER_MS)];
  if (ms < STARTS_MS) return 0;
  if (letter === undefined) return null;
  return /[aeiou]/i.test(letter) ? 1 : /\p{L}/u.test(letter) ? 0.5 : 0.1;
}

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function shake(el, props) {
  if (!speakers.has(el)) speakers.set(el, speaker(el, String(props.on)));
  speakers.get(el)?.(String(props.text ?? ""));
}

/** @param {HTMLElement} el @param {string} on */
function speaker(el, on) {
  // A page that was opened later does not know how far she is.
  let said = "", start = "live" in el.dataset ? 0 : -Infinity, smooth = 0;
  const quiet = () => { voice.from = null; };
  animate(el, (dt, now) => {
    start ||= now;
    // Once there was a sound, she is silent until the next clip comes, and that wakes the page.
    const waits = voice.sounds && !voice.loud;
    const loud = voice.loud ? voice.loud() : waits ? 0 : guess(said, now - start), to = place(on);
    if (loud === null || !to) {
      quiet();
      return false;
    }
    if (voice.from === null) {
      const she = document.getElementById("persona")?.getBoundingClientRect();
      Object.assign(voice, { from: she ? (100 * (she.left + she.width / 2)) / innerHeight : width(), at: now });
    }
    smooth += (loud - smooth) * (1 - Math.exp(-24 * dt));
    to.touch(to.ends()[1] - 4, Math.sin(now / BEAT_MS) * smooth * FORCE * dt);
    return !waits;
  }, quiet);
  return (/** @type {string} */ next) => {
    if (said && next !== said) start = 0;
    said = next;
  };
}
