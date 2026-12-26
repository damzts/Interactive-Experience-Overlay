// What a persona says. Each word is an element of its own, so that they can come one after the other. caption.css has the looks.

/** As long as the fade in caption.css. */
export const LEAVE_MS = 300;
/** Between two words, and from the first to the last, because a long line must not be late. */
const APART_MS = 70, MOST_MS = 1400;

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function speech(el, { text, tone, name, nth, look, side }) {
  // Only the time that it stays has changed, and the words must not come again.
  const is = JSON.stringify([text, tone, name, nth, look, side]);
  if (el.dataset.is === is) return;
  Object.assign(el.dataset, { is, tone, nth, caption: look.caption, words: look.words, side: side ?? "" });
  if (look.color) el.style.setProperty("--skin", look.color);
  else el.style.removeProperty("--skin");
  const box = document.createElement("div"), said = document.createElement("p");
  if (name) {
    const who = document.createElement("b");
    who.textContent = name;
    box.append(who, " ");
  }
  const words = String(text ?? "").split(/\s+/).filter(Boolean), apart = Math.min(APART_MS, MOST_MS / words.length);
  words.forEach((word, i) => {
    const one = document.createElement("span");
    one.textContent = word;
    one.style.setProperty("--at", `${Math.round(i * apart)}ms`);
    said.append(one, " ");
  });
  box.append(said);
  el.replaceChildren(box);
}
