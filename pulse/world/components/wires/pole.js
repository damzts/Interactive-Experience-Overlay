// The pole at the right edge, which holds the line. Its lamp and its dial are places of their own, dark and empty until
// somebody uses them.
import { offer, width } from "../../kit.js";

/** Measured from the right edge of the picture. */
const TIE = -12.68, SIDE = -8.98, BOX = -7.7;

/** @param {HTMLElement} el */
export default function pole(el) {
  el.style.left = "100%";
  if (el.firstChild) return;
  el.innerHTML = `<svg viewBox="0 0 100 100" stroke="var(--edge)" stroke-width="0.22">
    <defs><linearGradient id="metal"><stop stop-color="var(--lit)"/><stop offset="0.45" stop-color="var(--pole)"/></linearGradient></defs>
    <path d="M-2.6 4.7 Q0.2 4.9 4.2 5.4" fill="none" stroke="var(--wire)" stroke-width="0.46"/>
    <path d="M-2.6 4.4 L4.2 3.4" fill="none" stroke="var(--wire)" stroke-width="0.24" opacity="0.6"/>
    <rect x="${SIDE}" y="-1" width="2.6" height="103" fill="url(#metal)"/>
    <path d="M-8.4 14 L-13.2 7.6 M-7 14 L-2.2 7.6" stroke="var(--pole)" stroke-width="0.9"/>
    <rect x="-15.2" y="6.6" width="15" height="1.5" rx="0.3" fill="url(#metal)"/>
    <path d="M-13.2 6.6 v-1.1 h-0.7 v-1.3 h2.4 v1.3 h-0.7 v1.1 Z M-3.2 6.6 v-1.1 h-0.7 v-1.3 h2.4 v1.3 h-0.7 v1.1 Z" fill="var(--wire)" stroke="var(--under)"/>
    <rect x="-11.6" y="15.6" width="7.8" height="11.6" rx="0.8" fill="url(#metal)"/>
    <circle cx="-7.7" cy="17.6" r="0.95" fill="#0009"/><circle cx="-7.7" cy="22.6" r="2.7" fill="#0008"/>
    <path d="M-9.6 23.8 A2.2 2.2 0 1 1 -5.8 23.8" fill="none" stroke="var(--wire)" stroke-width="0.35"/>
</svg>`;
  // At 0 the line is tied to it. Anything lower is a spot on its left side, that far down.
  offer(el, "pole", { at: (down) => (down > 0 ? [width() + SIDE, down] : [width() + TIE, 4.8]) });
  offer(el, "lamp", { at: () => [width() + BOX, 17.6] });
  offer(el, "dial", { at: () => [width() + BOX, 22.7] });
}
