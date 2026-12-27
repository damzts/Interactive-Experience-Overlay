// The backs of many cards, thrown up at once when a raid comes. They are gone again before its own card has turned up.

export const MOST = 12;

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function burst(el, { cards }) {
  // It is no news on a page that was opened later.
  if (!("live" in el.dataset) || el.firstChild) return;
  for (let i = 0; i < cards; i++) {
    const back = document.createElement("div");
    back.className = "back";
    // From -1 at the left to 1 at the right.
    back.style.setProperty("--to", (cards > 1 ? (2 * i) / (cards - 1) - 1 : 0).toFixed(3));
    back.style.setProperty("--late", `${(i * 5) % cards * 25}ms`);
    el.append(back);
  }
}
