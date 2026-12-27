// @ts-check
// How lively chat is and what Claude cost: a pile that grows with each message, and shimmers while Claude works.
import { hand, kinds } from "../../sets/deck/hand.js";

export { kinds };
export default hand({ name: "deck-pile", shows: ["crowd", "usage", "work"], across: 18, piled: true, cards: false });
