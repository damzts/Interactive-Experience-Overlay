// A vote as rows: the question, and an answer in each row below it.
import { from } from "../../facts.js";
import * as sign from "../../kinds/sign.js";

export const kinds = { sign };
export default from({
  vote: ({ question, text, note, state, answers }, id) => [
    { kind: "sign", props: { title: question, text, note, tone: state } },
    // The winner stays beside the result, and the other answers go.
    ...answers.flatMap((/** @type {any} */ answer, /** @type {number} */ i) => (state === "open" || answer.won
      ? [{ kind: "sign", id: `${id}-${i + 1}`, props: { title: answer.call, text: answer.text, count: answer.count, at: i + 1, tone: state } }]
      : [])),
  ],
});
