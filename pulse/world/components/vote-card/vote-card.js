// A vote as rows: the question, and an answer in each row below it.
import { from, news, standing } from "../../facts.js";
import * as sign from "../../kinds/sign.js";

export const kinds = { sign };
export default from({
  vote: (vote, id) => [
    { kind: "sign", props: news.vote(vote) },
    ...standing(vote).map(({ call, text, count, at }) => ({ kind: "sign", id: `${id}-${at}`, props: { title: call, text, count, at, tone: vote.state } })),
  ],
});
