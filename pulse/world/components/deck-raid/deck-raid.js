// @ts-check
// A raid: cards are thrown up, and one says how many came.
import { hand, kinds } from "../../sets/deck/hand.js";

export { kinds };
export default hand({ name: "deck-raid", shows: ["raid"], across: 66 });
