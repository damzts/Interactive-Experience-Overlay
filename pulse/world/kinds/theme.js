/** The look of the page. The stylesheet lives in the prop's element, so it goes when the prop does.
 * @param {HTMLElement} el @param {Record<string, any>} props */
export default function theme(el, props) {
  const name = String(props.name);
  if (el.dataset.name === name) return;
  el.dataset.name = name;
  if (name === "plain") return el.replaceChildren();
  if (!/^[a-z]+(-[a-z]+)*$/.test(name)) return;
  const sheet = document.createElement("link");
  sheet.rel = "stylesheet";
  sheet.href = `/themes/${name}.css`;
  // The old look stays until the new one is here.
  sheet.onload = () => { while (sheet.previousSibling) sheet.previousSibling.remove(); };
  el.append(sheet);
}
