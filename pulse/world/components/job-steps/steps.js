// @ts-check
// One job: its name, and its steps from top to bottom. The last is where it is now.

/** As long as the transitions in job-steps.css. */
export const LEAVE_MS = 400;

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function steps(el, { title, tone, used, scroll_seconds, ended, jobs, steps: all }) {
  const first = !el.firstChild;
  if (first) {
    el.append(document.createElement("header"), document.createElement("div"));
    el.children[0].append(document.createElement("b"), document.createElement("small"));
  }
  const [head, line] = el.children;
  el.dataset.tone = tone;
  el.dataset.jobs = String(jobs);
  head.children[0].textContent = String(title ?? "");
  head.children[1].textContent = typeof used === "number" ? `${Math.round(100 * Math.min(1, Math.max(0, used)))}%` : "";

  const there = new Map([.../** @type {HTMLCollectionOf<HTMLElement>} */ (line.children)].filter((one) => !("gone" in one.dataset)).map((one) => [one.dataset.key, one]));
  all.forEach((/** @type {{ key: string, text: string }} */ { key, text }, /** @type {number} */ i) => {
    const old = there.get(key), one = old ?? step(key), last = i === all.length - 1;
    there.delete(key);
    // Those that were done when the page came do not come in one by one.
    if (!old) {
      one.toggleAttribute("data-new", !first);
      line.append(one);
    }
    one.dataset.at = last ? (ended ? "end" : "now") : "past";
    say(/** @type {HTMLElement} */ (one.firstElementChild), text, last && scroll_seconds);
  });
  for (const one of there.values()) {
    one.toggleAttribute("data-gone", true);
    setTimeout(() => one.remove(), LEAVE_MS);
  }
}

/** @param {string} key */
function step(key) {
  const one = document.createElement("div");
  one.dataset.key = key;
  one.append(document.createElement("p"));
  return one;
}

/** A long report goes by. It must not start over with each change on the stage. @param {HTMLElement} p @param {string} text @param {number | undefined} seconds */
function say(p, text, seconds) {
  p.toggleAttribute("data-scroll", Boolean(seconds));
  if (p.firstElementChild && p.textContent === text) return;
  const words = document.createElement("span");
  words.textContent = text;
  if (seconds) words.style.animationDuration = `${Number(seconds)}s`;
  p.replaceChildren(words);
}
