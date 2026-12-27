// @ts-check
// A vote as a card, with a card for each answer that stands the higher the more have chosen it.
import { hand, kinds } from "../../sets/deck/hand.js";

export { kinds };
export default hand({ name: "deck-vote", shows: ["vote"], across: 90 });
