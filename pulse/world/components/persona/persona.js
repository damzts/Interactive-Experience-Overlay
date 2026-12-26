// Who talks, and who thinks. Whoever talks is in front of whoever looks in. Nobody is drawn without a picture.
import { layered, lookOf, show, stands } from "../../facts.js";
import * as avatar from "./avatar.js";
import * as room from "./room.js";

export const kinds = { avatar, room };

/** @returns {import("../../facts.js").Look} */
export default () => (facts, now) => {
  const at = stands(facts, now), caption = facts.find(({ kind, props }) => kind === "caption" && props.by === "persona")?.props;
  /** @type {import("../../facts.js").Table} */
  const table = {
    speaker: (props) => {
      const { who, talking } = props;
      // A page without sound moves her mouthful by mouthful, by the letters of what she says.
      const said = talking && caption?.who?.id === who?.id ? caption?.text : undefined;
      const one = { ...props, thinking: !talking, moves: lookOf(who).moves, side: at.get(who?.id), said };
      return props.src ? [{ kind: "avatar", z: talking ? 1 : 0, props: one }] : [];
    },
  };
  const drawn = facts.flatMap((fact) => show(table, fact));
  return { drawn: layered([{ id: "room", kind: "room", z: -1, props: { sides: [...at.values()] } }, ...drawn]), until: Infinity };
};
