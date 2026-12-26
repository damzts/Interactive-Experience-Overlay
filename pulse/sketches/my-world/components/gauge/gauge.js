// A number between nothing and the most it can be: { title, value, most, unit }.
import { from } from "../../facts.js";

function gauge(el, { title, value, most, unit }) {
  if (!el.firstChild) el.append(...["b", "span", "i"].map((tag) => document.createElement(tag)));
  const [name, number, bar] = el.children;
  const part = Math.min(1, Math.max(0, Number(value) / Number(most) || 0));
  name.textContent = String(title ?? "");
  number.textContent = `${value} ${unit ?? ""}`;
  bar.style.setProperty("--part", String(part));
  el.dataset.tone = part > 0.85 ? "failed" : "";
}

export const kinds = { gauge: { default: gauge } };
export default from({ gauge: () => [{ kind: "gauge" }] });
