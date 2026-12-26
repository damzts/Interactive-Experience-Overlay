// @ts-check
// The tab. Long words get smaller, and what still does not fit goes by once.

/** As long as it takes to slide back in hint-tab.css. */
export const LEAVE_MS = 450;
/** The smallest letters, as a part of the usual ones, and how fast more than that goes by, in lines a second. */
const LEAST = 0.66, STEP = 0.04, LINES = 0.5;

/** The page calls this for every change on the stage. @param {HTMLElement} el @param {Record<string, any>} props */
export default function tab(el, { title, text, tone }) {
  if (!el.firstChild) {
    el.append(...["b", "p"].map((tag) => {
      const part = document.createElement(tag);
      part.append(document.createElement("span"));
      return part;
    }));
    // The theme may bring other letters, and OBS another size.
    new ResizeObserver(() => fit(el)).observe(el);
  }
  el.dataset.tone = String(tone);
  const words = [title, text].map((one) => String(one ?? ""));
  const spans = /** @type {HTMLElement[]} */ ([...el.children].map((part) => part.firstElementChild));
  if (spans.every((span, i) => span.textContent === words[i])) return;
  spans.forEach((span, i) => { span.textContent = words[i]; });
  /** @type {HTMLElement} */ (el.children[1]).hidden = !words[1];
  fit(el);
}

/** @param {HTMLElement} el */
function fit(el) {
  for (const part of /** @type {HTMLElement[]} */ ([...el.children])) {
    const span = /** @type {HTMLElement} */ (part.firstElementChild);
    let size = 1;
    const over = () => {
      part.style.fontSize = `${size}em`;
      return Math.max(0, span.offsetHeight - part.clientHeight);
    };
    while (over() && size > LEAST) size = Math.max(LEAST, size - STEP);
    const more = over(), line = parseFloat(getComputedStyle(span).lineHeight) || 1;
    part.toggleAttribute("data-long", more > 0);
    part.style.setProperty("--more", `${-more}px`);
    part.style.setProperty("--seconds", `${(more / line / LINES).toFixed(1)}s`);
  }
}
