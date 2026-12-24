// @ts-check
// The whole of the page's knowledge: what the hub says is on stage. Pure, so it can be
// tested against the golden frames with `node --test`.

/**
 * @typedef {{ id: string, kind: string, props: Record<string, unknown>, expires_at?: number, live?: boolean }} Fact
 * @typedef {{ props: Map<string, Fact> }} State In the order in which each first appeared.
 */

/** @returns {State} */
export const empty = () => ({ props: new Map() });

/** @param {State} state @param {any} frame @param {number} now @returns {State} */
export function reduce(state, frame, now) {
  if (frame.t === "stage") {
    const facts = frame.props.map((/** @type {any} */ { id, kind, props, expires_at }) => [id, { id, kind, props, expires_at }]);
    return { props: new Map(facts) };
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
    props: merged,
    // It came while this page was open, and was not found in a snapshot.
    live: old ? old.live : true,
    expires_at: ttl === undefined ? old?.expires_at : ttl === null ? undefined : now + ttl,
  };
  return { props: new Map(state.props).set(body.id, next) };
}

/** @param {State} state @param {string[]} ids @returns {State} */
function without(state, ids) {
  const props = new Map(state.props);
  for (const id of ids) props.delete(id);
  return { props };
}

/** Drops what is overdue. Only needed while the hub, which owns expiry, is unreachable.
 * @param {State} state @param {number} now @returns {State} */
export function expire(state, now) {
  const due = [...state.props.values()].filter((p) => p.expires_at !== undefined && p.expires_at <= now);
  return due.length ? without(state, due.map((p) => p.id)) : state;
}
