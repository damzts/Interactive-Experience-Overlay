// @ts-check
// Sessions and tasks, a card for each. What ended last is in front.
import { hand, kinds } from "../../sets/deck/hand.js";

export { kinds };
export default hand({ name: "deck-job", shows: ["job"], across: 66 });
