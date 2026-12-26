// What stands on the street, as drawings. Lengths are in hundredths of the canvas height, and up from the ground is less than 0.

/** Which of them is the home, where the light is on while somebody talks or thinks. It is on the left, so that a narrow
 * canvas has it too, and no picture of a persona stands in front of it. But it is not at the end, where the title of `now-card` is. */
export const HOME = 5;
/** The middle of its window, and the window. */
export const PANE = { x: 3.5, y: -2.25 };
export const BIG = "M2.4 -1.35V-2.3A1.1 1.1 0 0 1 4.6 -2.3V-1.35Z";
/** From the top of the component. The rest is pavement. */
export const GROUND = 7.4;

/** `w` is how wide it is, and `panes` are the middles of its windows, in the order in which they light up. Smoke comes out at
 * `stack`, and `top` is where a flag or a vane stands. Neither is higher than 4.1, or it would reach into a caption. The roof is behind the wall, and `over` is in front of both. */
export const HOUSES = {
  cottage: {
    w: 5.2, roof: "M-0.45 -1.55L2.6 -3.75L5.65 -1.55Z", wall: "M0 0V-1.75L2.6 -3.35L5.2 -1.75V0Z", door: 2.6,
    panes: [[1.05, -1], [4.15, -1], [2.6, -2.3]], stack: [4.15, -3.55], top: [2.6, -3.75],
  },
  tall: {
    w: 3.9, roof: "M-0.15 0V-3.2H0.4V-3.65H1V-4.1H2.9V-3.65H3.5V-3.2H4.05V0Z", wall: "M0 0V-2.95H0.55V-3.4H1.15V-3.85H2.75V-3.4H3.35V-2.95H3.9V0Z", door: 1.95,
    panes: [[2.85, -2.35], [1.05, -2.35], [1.95, -3.25], [3, -0.95], [0.9, -0.95]], stack: [3.2, -4.1], top: [1.95, -4.1],
  },
  long: {
    w: 7.8, roof: "M-0.35 -1.6L0.95 -3.1H6.85L8.15 -1.6Z", wall: "M0 0V-1.65H3.05V-2.55L3.9 -3.25L4.75 -2.55V-1.65H7.8V0Z", door: 3.9,
    panes: [[1.05, -0.95], [3.9, -2.2], [6.75, -0.95], [2.5, -0.95], [5.3, -0.95]], stack: [6.1, -3.85], top: [1.9, -3.1],
  },
  flat: {
    w: 4.9, roof: "M-0.25 -3.35V-3.8H5.15V-3.35Z", wall: "M0 0V-3.45H4.9V0Z", door: 2.45,
    panes: [[0.95, -2.65], [3.95, -1.4], [2.45, -2.65], [0.95, -1.4], [3.95, -2.65]], stack: [4.1, -4.1], top: [1.3, -3.8],
  },
  mansard: {
    w: 5.8, roof: "M-0.3 -1.6L0.4 -3.2H5.4L6.1 -1.6Z", wall: "M0 0V-1.7H5.8V0Z", door: 2.9,
    panes: [[1.95, -2.4], [4.8, -0.95], [3.85, -2.4], [1, -0.95]], stack: [4.7, -3.9], top: [2.9, -3.2],
  },
  lean: {
    w: 4.4, roof: "M-0.35 -2.2V-2.6L4.75 -3.75V-3.3Z", wall: "M0 0V-2.4L4.4 -3.4V0Z", door: 2.2,
    panes: [[3.35, -2.4], [0.95, -1], [3.45, -1], [1.5, -2.05]], stack: [1, -3.55], top: [4.2, -3.6],
  },
  tower: {
    w: 2.8, roof: "M-0.35 -2.7L1.4 -4.1L3.15 -2.7Z", wall: "M0 0V-2.95H2.8V0Z", door: 1.4,
    panes: [[1.4, -2.3], [0.75, -1.35], [2.05, -1.35]], top: [1.4, -4.1],
  },
  home: {
    w: 7, roof: "M-0.5 -1.5L3.5 -4.5L7.5 -1.5Z", wall: "M0 0V-1.75L3.5 -4.05L7 -1.75V0Z", door: 3.5, over: `<path class="big" d="${BIG}"/>`,
    panes: [[1.1, -0.95], [5.9, -0.95]], stack: [5.6, -4.05],
  },
};
/** From the left end, over and over. */
export const ROW = ["flat", "cottage", "tall", "long", "tower", "mansard", "lean", "cottage", "flat", "tall", "mansard"];

const DOOR = "M-0.4 0V-0.95A0.4 0.4 0 0 1 0.4 -0.95V0Z";
/** With an outline, so that it is seen over a bright game too. */
const line = (/** @type {string} */ name, /** @type {string} */ d) => `<path class="${name} back" d="${d}"/><path class="${name}" d="${d}"/>`;
const SMOKE = `<g class="smoke">${line("thread", "M0 0C0.5 -0.25 -0.45 -0.5 0 -0.78S0.1 -1.1 0.4 -1.3")}</g>`;
const pane = (/** @type {string} */ id, /** @type {number[]} */ [x, y]) => `<g class="pane" data-id="${id}" transform="translate(${x} ${y})">
  <circle r="1.5" fill="url(#pane-light)"/><path d="M-0.36 -0.45H0.36V0.45H-0.36Z"/><path class="bar" d="M0 -0.45V0.45M-0.36 -0.05H0.36"/></g>`;
const LAMP = `<g class="light"><circle cy="-2.7" r="1.9" fill="url(#lamp-light)"/><ellipse cy="0.1" rx="1.8" ry="0.3" fill="url(#lamp-light)"/></g>
  ${line("post", "M0 0V-2.35M-0.3 0H0.3M-0.28 -2.3H0.28M-0.42 -3.02H0.42L0 -3.3Z")}<path class="flame" d="M-0.24 -2.38L-0.34 -2.95H0.34L0.24 -2.38Z"/>`;
/** On the roof, by what is at the start of the id. */
export const ROOF = {
  flag: `${line("post", "M0 0.4V-1.25")}<path class="cloth" d="M0.05 -1.25H1.3L0.95 -0.88L1.3 -0.5H0.05Z"/>`,
  vane: `${line("post", "M0 0.4V-1.2M-0.28 -0.4H0.28")}<g class="arrow">${line("post", "M-0.75 -0.85H0.6M-0.75 -1.05V-0.65")}<path class="tip" d="M0.45 -1.15L1 -0.85L0.45 -0.55Z"/></g>`,
};
/** On the lots, so that one without a house is not bare. Each is smaller than every house, which hides it. */
const TREES = [
  `<path class="tree" d="M-0.12 0V-0.8H0.12V0Z"/><circle class="tree" cy="-1.45" r="0.9"/>`,
  "",
  `<path class="tree" d="M-0.12 0V-0.5H0.12V0ZM-0.95 -0.4L0 -2.6L0.95 -0.4Z"/>`,
  `<path class="tree" d="M-1.3 0C-1.4 -0.7 -0.8 -0.9 -0.6 -0.75C-0.4 -1.3 0.4 -1.25 0.5 -0.8C1 -1 1.4 -0.6 1.3 0Z"/>`,
];

const glow = (/** @type {string} */ id, /** @type {string} */ colour) => `<radialGradient id="${id}"><stop stop-color="${colour}" stop-opacity="0.5"/>
  <stop offset="0.45" stop-color="${colour}" stop-opacity="0.16"/><stop offset="1" stop-color="${colour}" stop-opacity="0"/></radialGradient>`;

/** All that can ever be there. What is there now has the mark `data-on`.
 * @param {{ lots: { name: keyof typeof HOUSES, x: number, w: number, flip: boolean, roof?: keyof typeof ROOF }[], lamps: number[] }} street @param {number} width */
export function drawing({ lots, lamps }, width) {
  const house = lots.map(({ name, x, flip, roof }, at) => {
    const one = HOUSES[name], [sx, sy] = one.stack ?? [], [tx, ty] = one.top ?? [];
    return `<g transform="translate(${(flip ? x + one.w : x).toFixed(2)} 0)${flip ? " scale(-1 1)" : ""}"><g class="house" data-id="house-${at}" data-tint="${at % 3}">
      ${sx ? `<g class="up" data-id="stack-${at}"><g transform="translate(${sx} ${sy})">${SMOKE}<path class="brick" d="M-0.35 0H0.35V1.4H-0.35Z"/></g></g>` : ""}
      ${roof ? `<g class="up ${roof}" data-id="${roof}-${at}"><g transform="translate(${tx} ${ty})">${ROOF[roof]}</g></g>` : ""}
      <path class="roof" d="${one.roof}"/><path class="wall" d="${one.wall}"/><path class="door" d="${DOOR}" transform="translate(${one.door} 0)"/>${one.over ?? ""}
      ${one.panes.map((where, i) => pane(`pane-${at}-${i}`, where)).join("")}</g></g>`;
  });
  const tree = lots.map(({ x, w }, at) => (at === HOME ? "" : `<g transform="translate(${(x + w / 2).toFixed(2)} 0)">${TREES[at % TREES.length]}</g>`));
  const lamp = lamps.map((x, i) => `<g transform="translate(${x.toFixed(2)} 0.1)"><g class="lamp" data-id="lamp-${i}">${LAMP}</g></g>`);
  return `<defs>${glow("pane-light", "var(--asks)")}${glow("lamp-light", "var(--accent)")}</defs>
    <g transform="translate(0 ${GROUND})">${tree.join("")}${house.join("")}<path class="pavement" d="M-1 0H${(width + 1).toFixed(2)}V2H-1Z"/>${lamp.join("")}</g>`;
}
