// @ts-check
// A vote as a race. Each answer has a lane, and its marker is as far as it has votes. Nobody is through before the vote is decided.
import { from, news } from "../../facts.js";
import * as race from "./race.js";

export const kinds = { race };

/** So many votes the one in front is always short of the end, so each further one brings it closer and none ends the race. */
const SHORT = 3;

/** How far each is, from 0 to 1, and whether nobody has more. With a tie, several are in front, and nobody is if too few voted.
 * @param {{ count: number, won: boolean }[]} answers @param {string} state */
export function places(answers, state) {
  const counts = answers.map(({ count }) => Number(count) || 0), most = Math.max(0, ...counts);
  return counts.map((count, i) => {
    const won = state === "done" && answers[i].won;
    return { far: won ? 1 : count / (most + SHORT), first: won || (state === "open" && most > 0 && count === most) };
  });
}

export default from({
  vote(vote) {
    const { title, text, note } = news.vote(vote), at = places(vote.answers, vote.state);
    const lanes = vote.answers.map((/** @type {any} */ { call, text, count }, /** @type {number} */ i) => ({ call, text, count, ...at[i] }));
    // How to vote is in the markers already.
    return [{ kind: "race", props: { state: vote.state, title, text: vote.state === "open" ? note : text, lanes } }];
  },
});
