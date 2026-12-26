// The persona on screen: the owner's picture. While she thinks she only looks in from the edge, and she steps out to talk.
// Outside to inside, one element is her place, one comes and goes, one moves, and one is the picture. persona.css has all that moves
// but her voice, which stretches her.
import { animate, voice } from "../../kit.js";
import { guess } from "../../kinds/voice.js";
import { place } from "./place.js";

/** As long as she takes to go in persona.css. */
export const LEAVE_MS = 1500;
/** How much taller and narrower the loudest sound makes her. */
const TALLER = 0.05, NARROWER = 0.02;

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function avatar(el, { src, side, talking, thinking, moves, mood, said }) {
  // It measures, so it has to be before there is anything that could begin to move.
  const { at, mirrored, x, y } = place(/** @type {HTMLElement} */ (el.closest(".component")), side);
  Object.assign(el.dataset, { side: at, moves, mood, said: said ?? "" });
  el.style.translate = `${x}px ${y}px`;
  el.toggleAttribute("data-mirrored", mirrored);
  el.toggleAttribute("data-talking", Boolean(talking));
  el.toggleAttribute("data-thinking", Boolean(thinking));
  if (!el.firstChild) {
    el.innerHTML = "<div><div><div></div></div></div>";
    speak(el, /** @type {HTMLElement} */ (el.firstChild));
  }
  const picture = /** @type {HTMLElement} */ (el.querySelector("div:empty"));
  picture.style.backgroundImage = `url("${src}")`;
}

/** @param {HTMLElement} el @param {HTMLElement} body */
function speak(el, body) {
  let said = "", start = 0, smooth = 0;
  animate(el, (dt, now) => {
    if (said !== el.dataset.said) [said, start] = [el.dataset.said ?? "", now];
    const talks = "talking" in el.dataset && !("leaving" in el.dataset);
    // Once there was a sound, she is silent until the next clip comes, and that wakes the page.
    const loud = !talks ? null : voice.loud ? voice.loud() : voice.sounds ? null : guess(said, now - start);
    smooth += ((loud ?? 0) - smooth) * (1 - Math.exp(-18 * dt));
    if (loud === null && smooth < 0.01) smooth = 0;
    body.style.scale = `${1 - NARROWER * smooth} ${1 + TALLER * smooth}`;
    return loud !== null || smooth > 0;
  });
}
