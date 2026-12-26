// Who talks, and who thinks. Whoever talks is in front of whoever looks in. Nobody is drawn without a picture.
import { from } from "../../facts.js";
import * as avatar from "./avatar.js";

export const kinds = { avatar };
export default from({
  speaker: (props) => (props.src ? [{ kind: "avatar", z: props.talking ? 1 : 0, props: { ...props, thinking: !props.talking } }] : []),
});
