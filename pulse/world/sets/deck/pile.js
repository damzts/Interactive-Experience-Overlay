// The pile: a card for each message of the last while. The top one shimmers while Claude works, and says what was used.

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function pile(el, { cards, text, works }) {
  if (!el.firstChild) {
    el.innerHTML = '<div class="back"></div><div class="top"><i></i><small></small></div>';
  }
  const top = /** @type {HTMLElement} */ (el.lastElementChild);
  while (el.children.length < cards + 2) {
    const back = document.createElement("div"), at = el.children.length - 1;
    back.className = "back";
    back.style.setProperty("--at", String(at));
    // Never quite on each other, and always in the same way.
    back.style.setProperty("--turn", String(((at * 7) % 5) - 2));
    top.before(back);
  }
  [...el.children].forEach((back, i) => back !== top && back.toggleAttribute("data-off", i > cards));
  top.style.setProperty("--at", String(cards));
  top.style.setProperty("--turn", String(cards ? ((cards * 7) % 5) - 2 : 0));
  /** @type {Element} */ (top.lastElementChild).textContent = String(text ?? "");
  el.toggleAttribute("data-works", works);
}
