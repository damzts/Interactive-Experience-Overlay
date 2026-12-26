// What every program here needs to join the hub, which hands it the three values.
const { PULSE_URL, PULSE_WHO, PULSE_KEY } = process.env;

/** @param {string[]} hear @param {(signal: any) => void} on */
export function join(hear = [], on = () => {}) {
  return new Promise((ready) => {
    const hub = new WebSocket(PULSE_URL);
    const send = (frame) => hub.send(JSON.stringify(frame));
    const say = (topic, body, re) => send({ t: "say", topic, body, re });
    hub.onopen = () => send({ t: "join", v: 1, who: PULSE_WHO, key: PULSE_KEY, hear });
    // Without this it would run on after the hub has ended.
    hub.onclose = () => process.exit();
    hub.onmessage = ({ data }) => {
      const got = JSON.parse(data);
      if (got.t === "nope") console.log(`${PULSE_WHO} was refused: ${got.why}`);
      if (got.t === "ready") ready(say);
      if (got.t === "signal") on(got);
    };
  });
}
