// @ts-check
// The picture of a persona, in a frame that hangs from the line.
import person from "../person.js";
import { hang } from "./hung.js";

/** @param {HTMLElement} el @param {Record<string, any>} props */
export default function frame(el, props) {
  person(el, props);
  hang(el, String(props.on), 260);
}
