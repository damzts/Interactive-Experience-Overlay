// @ts-check
// The typing. All of the words are there from the start, and those that are not typed yet are not seen, so no line ever breaks anew.
import { animate } from "../../kit.js";

/** All is deleted in the first of these, and then the plate goes. */
const DELETE_MS = 550, FADE_MS = 200;
export const LEAVE_MS = DELETE_MS + FADE_MS;
/** In a second. A long text is typed faster, so that nobody waits longer than this for its end. */
const LETTERS = 32, MOST_SECONDS = 3.5;
/** The smallest letters, as a part of the usual ones. */
const LEAST = 0.66, STEP = 0.04;

/** What a reader takes for one letter, also with an accent or as an emoji. @param {string} text */
export const letters = (text) => [...new Intl.Segmenter().segment(text)].map(({ segment }) => segment);

/** `at` is how many letters are typed. @typedef {{ title: string[], text: string[], at: number, from: number, shown: number }} Typing */
/** @type {WeakMap<HTMLElement, Typing>} */
const all = new WeakMap();

/** The page calls this for every change on the stage. @param {HTMLElement} el @param {Record<string, any>} props */
export default function typed(el, props) {
  el.dataset.tone = String(props.tone);
  const title = letters(String(props.title ?? "")), text = letters(String(props.text ?? "")), old = all.get(el);
  if (old && old.title.join("") === title.join("") && old.text.join("") === text.join("")) return;
  // Of a new text only what is different is typed. A page that was opened later does not type at all.
  const next = [...title, ...text], before = old ? [...old.title, ...old.text] : [];
  const same = next.findIndex((one, i) => one !== before[i]);
  const at = old ? Math.min(old.at, same < 0 ? next.length : same) : "live" in el.dataset ? 0 : next.length;
  all.set(el, { title, text, at, from: 0, shown: -1 });
  if (!old) {
    const lines = document.createElement("p");
    lines.append(...["b", "b", "span", "span"].map((tag) => document.createElement(tag)));
    el.append(lines);
    new ResizeObserver(() => fit(el)).observe(el);
    animate(el, (dt) => step(el, dt));
  }
  write(el);
  fit(el);
}

/** @param {HTMLElement} el @param {number} dt */
function step(el, dt) {
  const mine = /** @type {Typing} */ (all.get(el)), most = mine.title.length + mine.text.length;
  if ("leaving" in el.dataset) {
    mine.from ||= mine.at;
    mine.at = Math.max(0, mine.at - (dt * mine.from * 1000) / DELETE_MS);
  } else {
    mine.from = 0;
    mine.at = Math.min(most, mine.at + dt * Math.max(LETTERS, most / MOST_SECONDS));
  }
  write(el);
  return "leaving" in el.dataset ? mine.at > 0 : mine.at < most;
}

/** @param {HTMLElement} el */
function write(el) {
  const mine = /** @type {Typing} */ (all.get(el)), { title, text } = mine, now = Math.floor(mine.at);
  if (now === mine.shown) return;
  mine.shown = now;
  // Of the title and of the text, what is typed and what is not.
  const parts = /** @type {HTMLElement[]} */ ([.../** @type {Element} */ (el.firstElementChild).children]);
  const inTitle = Math.min(now, title.length), inText = now - inTitle;
  [title.slice(0, inTitle), title.slice(inTitle), text.slice(0, inText), text.slice(inText)].forEach((some, i) => { parts[i].textContent = some.join(""); });
  // The cursor stands behind the last letter that is seen.
  parts.forEach((part, i) => part.toggleAttribute("data-cursor", i === (inText ? 2 : 0)));
  el.toggleAttribute("data-stands", now === title.length + text.length);
  follow(el);
}

/** Letters get smaller until all fits. @param {HTMLElement} el */
function fit(el) {
  const lines = /** @type {HTMLElement} */ (el.firstElementChild);
  for (let size = 1; ; size = Math.max(LEAST, size - STEP)) {
    lines.style.fontSize = `${size}em`;
    if (size === LEAST || lines.offsetHeight <= el.clientHeight) break;
  }
  follow(el);
}

/** What still does not fit moves up, so that the line that is typed is seen. @param {HTMLElement} el */
function follow(el) {
  const lines = /** @type {HTMLElement} */ (el.firstElementChild), over = lines.offsetHeight - el.clientHeight;
  const typing = lines.querySelector("[data-cursor]")?.getClientRects(), last = typing?.[typing.length - 1];
  const low = last ? last.bottom - lines.getBoundingClientRect().top : 0;
  lines.style.top = over > 0 ? `${-Math.min(over, Math.max(0, low + 2 - el.clientHeight))}px` : `${-over / 2}px`;
}
