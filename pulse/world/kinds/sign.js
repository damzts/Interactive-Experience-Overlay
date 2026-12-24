// A question to chat, or with `at` one of its answers and how many are for it.

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function sign(el, props) {
  const { at = 0, count } = props;
  if (!el.firstChild) el.append(...["b", "span", "small", "strong"].map((tag) => document.createElement(tag)));
  const [title, text, note, number] = el.children;
  el.dataset.tone = String(props.tone ?? "");
  el.toggleAttribute("data-answer", at > 0);
  el.dataset.count = String(count ?? 0);
  title.textContent = String(props.title ?? "");
  text.textContent = String(props.text ?? "");
  note.textContent = String(props.note ?? "");
  number.textContent = at ? String(count ?? 0) : "";
}
