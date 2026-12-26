// Where she stands. Her own place is that in world.toml. On the other side it is the same place mirrored, and from the top she hangs.

/** `x` and `y` are pixels from her own place. @param {HTMLElement} box Her component. @param {string | undefined} side */
export function place(box, side) {
  const { offsetLeft: left, offsetTop: top, offsetWidth: width, offsetHeight: height } = box;
  const own = left + width / 2 < innerWidth / 2 ? "left" : "right";
  const at = side ?? own, mirrored = !at.endsWith(own), hangs = at.startsWith("top");
  const x = mirrored ? innerWidth - 2 * left - width : 0, y = hangs ? -top : 0;
  return { at, mirrored, x, y, left: left + x, right: left + x + width, top: top + y, bottom: top + y + height };
}
