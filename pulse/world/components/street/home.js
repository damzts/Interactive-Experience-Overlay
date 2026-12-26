// The light in the big window of the home, for as long as somebody talks or thinks. The house itself is part of the street.
import { fit } from "./fit.js";
import { BIG, GROUND, HOME, PANE } from "./houses.js";
import { layout } from "./plan.js";

/** As long as it takes to go out in street.css. */
export const LEAVE_MS = 700;

/** @param {HTMLElement} el */
export default function home(el) {
  if (el.firstChild) return;
  fit(el, (svg, width) => {
    const { x, y } = PANE;
    svg.innerHTML = `<defs><radialGradient id="home-light"><stop stop-color="var(--asks)" stop-opacity="0.75"/><stop offset="0.4" stop-color="var(--asks)" stop-opacity="0.3"/>
      <stop offset="1" stop-color="var(--asks)" stop-opacity="0"/></radialGradient></defs>
      <g transform="translate(${layout(width).lots[HOME].x.toFixed(2)} ${GROUND})"><circle cx="${x}" cy="${y}" r="4.6" fill="url(#home-light)"/>
      <ellipse cx="${x}" cy="0.1" rx="4.2" ry="0.5" fill="url(#home-light)"/><path class="shine" d="${BIG}"/>
      <path class="who" d="M${x - 0.62} -1.35C${x - 0.62} -1.85 ${x - 0.3} -1.9 ${x} -1.9S${x + 0.62} -1.85 ${x + 0.62} -1.35Z"/><circle class="who" cx="${x}" cy="-2.25" r="0.38"/></g>`;
  });
}
