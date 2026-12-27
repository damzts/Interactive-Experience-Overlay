// The pile: a card for each message of the last while, or for each call to Claude. The top one shimmers while Claude works, and may say something.

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function pile(el, { cards, works, title, text, calls }) {
  if (!el.firstChild) {
    el.innerHTML = '<div class="back"></div><div class="top"><i></i><div><b></b><small></small></div></div>';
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
  el.toggleAttribute("data-works", works);
  const said = /** @type {HTMLElement} */ (top.lastElementChild);
  said.hidden = !title;
  [title, text].forEach((words, i) => { said.children[i].textContent = String(words ?? ""); });
  // The next call lies on top with the new sum, also when the pile grows no more. What came before the page is no news.
  const before = Number(el.dataset.calls ?? calls);
  el.dataset.calls = String(calls ?? 0);
  if (calls > before) top.animate([{ translate: "0 -120%", opacity: 0 }, { opacity: 1, offset: 0.5 }, {}], { duration: 450, easing: "cubic-bezier(0.3, 0, 0.3, 1)" });
}
