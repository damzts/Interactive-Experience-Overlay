// @ts-check
// Letters of lamps, five wide and seven high. A letter that is not here is taken from the font of the theme.

export const HIGH = 7;
const WIDE = 5;
/** Of each letter its columns from the left, and of each column the lamps from the top as bits, the first of them the lowest bit. */
const SHAPES = `0 3e5149453e 1 427f40 2 4261514946 3 2141454b31 4 1814127f10 5 2745454539 6 3c4a494930 7 0171090503 8 3649494936 9 064949291e
A 7e1111117e B 7f49494936 C 3e41414122 D 7f4141221c E 7f49494941 F 7f09090901 G 3e4149497a H 7f0808087f I 417f41 J 2040413f01 K 7f08142241
L 7f40404040 M 7f020c027f N 7f0408107f O 3e4141413e P 7f09090906 Q 3e4151215e R 7f09192946 S 4649494931 T 01017f0101 U 3f4040403f
V 1f2040201f W 3f4038403f X 6314081463 Y 0708700807 Z 6151494543 ! 5f + 08083e0808 - 08080808 . 6060 , 5030 : 3636 $ 242a7f2a12 ~ 0804081008 < 08142241 % 2313086462
# 147f147f14 / 2010080402 ? 0201510906 _ 40404040 € 143e555541`;
/** @type {Map<string, number[]>} */
const letters = new Map([[" ", [0, 0]]]);
const words = SHAPES.split(/\s+/);
for (let i = 0; i < words.length; i += 2) letters.set(words[i], (words[i + 1].match(/../g) ?? []).map((two) => parseInt(two, 16)));

/** Accents would need lamps above the letter, so they are left out. @param {string} text */
const plain = (text) => [...text.toUpperCase().normalize("NFD").replace(/\p{M}/gu, "").normalize("NFC")];

/** @param {string} letter */
function shape(letter) {
  const known = letters.get(letter);
  if (known) return known;
  const made = sampled(letter);
  letters.set(letter, made);
  return made;
}

/** @param {string} letter @returns {number[]} */
function sampled(letter) {
  const page = globalThis.document?.createElement("canvas").getContext?.("2d", { willReadFrequently: true });
  if (!page) return [0x7f, 0x41, 0x7f];
  // Four points for each lamp, so that thin lines are not lost.
  const wide = (WIDE + 2) * 4, high = HIGH * 4;
  Object.assign(page.canvas, { width: wide, height: high });
  Object.assign(page, { font: `600 ${high}px system-ui`, textBaseline: "middle", textAlign: "center" });
  page.fillText(letter, wide / 2, high / 2 + 1, wide);
  const { data } = page.getImageData(0, 0, wide, high);
  const columns = Array.from({ length: WIDE + 2 }, (_, x) => {
    let bits = 0;
    for (let y = 0; y < HIGH; y++) {
      let ink = 0;
      for (let i = 0; i < 16; i++) ink += data[((y * 4 + (i >> 2)) * wide + x * 4 + (i & 3)) * 4 + 3];
      if (ink > 16 * 90) bits |= 1 << y;
    }
    return bits;
  });
  while (columns.length > 1 && !columns[0]) columns.shift();
  while (columns.length > 1 && !columns[columns.length - 1]) columns.pop();
  return columns;
}

/** The columns of a text, with one that is dark between two letters. As many whole letters as fit in `room`.
 * @param {string} text @param {number} [room] @returns {number[]} */
export function columns(text, room = Infinity) {
  /** @type {number[]} */
  const all = [];
  for (const letter of plain(text)) {
    const next = shape(letter);
    if (all.length + next.length + 1 > room + 1) break;
    all.push(...next, 0);
  }
  return all.slice(0, -1);
}
