// @ts-check
// The whole of the page's knowledge: what the hub says is on stage. Pure, so it can be
// tested against the golden frames with `node --test`.

/**
 * @typedef {{ id: string, kind: string, area: string, props: Record<string, unknown>, z: number,
 *             seq: number, expires_at?: number, live?: boolean }} Prop
 * @typedef {{ props: Map<string, Prop>, next: number }} State
 */

/** @returns {State} */
export const empty = () => ({ props: new Map(), next: 0 });

/** Props bottom to top: by z, then by when each first appeared. @param {State} state */
export const layers = (state) => [...state.props.values()].sort((a, b) => a.z - b.z || a.seq - b.seq);

/** @param {State} state @param {any} frame @param {number} now @returns {State} */
export function reduce(state, frame, now) {
  if (frame.t === "stage") {
    const props = new Map();
    frame.props.forEach((/** @type {any} */ p, /** @type {number} */ seq) => {
      props.set(p.id, { id: p.id, kind: p.kind, area: p.area, props: p.props, z: p.z, seq, expires_at: p.expires_at });
    });
    return { props, next: props.size };
  }
  if (frame.t !== "signal") return state;
  const { topic, body } = frame;
  if (topic === "stage.put") return put(state, body, now);
  if (topic === "stage.remove") return without(state, [body.id]);
  if (topic === "stage.clear") return without(state, body.ids);
  return state;
}

/** @param {State} state @param {any} body @param {number} now @returns {State} */
function put(state, body, now) {
  const old = state.props.get(body.id);
  const merged = { ...old?.props, ...body.props };
  for (const key of Object.keys(merged)) if (merged[key] === null) delete merged[key];
  const ttl = body.ttl_ms;
  const next = {
    id: body.id,
    kind: body.kind,
    area: body.area ?? old?.area ?? "sky",
    props: merged,
    z: body.z ?? old?.z ?? 0,
    seq: old?.seq ?? state.next,
    // It came while this page was open, and was not found in a snapshot.
    live: old ? old.live : true,
    expires_at: ttl === undefined ? old?.expires_at : ttl === null ? undefined : now + ttl,
  };
  return { props: new Map(state.props).set(body.id, next), next: old ? state.next : state.next + 1 };
}

/** @param {State} state @param {string[]} ids @returns {State} */
function without(state, ids) {
  const props = new Map(state.props);
  for (const id of ids) props.delete(id);
  return { ...state, props };
}

/** Drops what is overdue. Only needed while the hub, which owns expiry, is unreachable.
 * @param {State} state @param {number} now @returns {State} */
export function expire(state, now) {
  const due = [...state.props.values()].filter((p) => p.expires_at !== undefined && p.expires_at <= now);
  return due.length ? without(state, due.map((p) => p.id)) : state;
}
