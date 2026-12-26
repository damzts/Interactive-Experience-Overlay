// A message of chat, which is not seen. It touches the strip somewhere else each time.
import { place } from "../../kit.js";

const FORCE = 95, MOST = 4;

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function beat(el, { on, messages }) {
  const before = Number(el.dataset.messages ?? messages);
  el.dataset.messages = String(messages);
  for (let i = 0; i < Math.min(MOST, messages - before); i++) place(on)?.touch(((messages - i) * 23) % 56, FORCE);
}
