// @ts-check
// All that the wires tell, in one hand of cards with a pile beside it.
import { hand, kinds } from "../../sets/deck/hand.js";

export { kinds };
export default hand({ name: "deck", shows: ["crowd", "raid", "vote", "job", "work", "usage", "question", "notice", "caption", "speaker"], across: 128, piled: true });
